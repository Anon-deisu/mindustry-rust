// Source: tools/src/mindustry/tools/MapFixer.java
use crate::{Result, files, headless_setup::HeadlessSetup};
use mindustry::{
    arc::{math::Mathf, util::log},
    content::{Blocks, Planets},
    ctype::ContentType,
    game::{MapObjectiveKind, Team, team::SHARDED},
    io::map_io,
    logic::{LInstruction, LogicObject},
    maps::Map,
    world::blocks::logic::runtime::LogicState,
};
use mindustry_server::ServerRuntime;
use std::path::Path;

pub fn fix_maps(assets: &Path) -> Result<()> {
    log::set_use_colors(false);
    let assets = std::path::absolute(assets)?;
    let paths = files(&assets.join("maps"))?;
    let HeadlessSetup {
        mut runtime,
        mut editor,
    } = HeadlessSetup::setup(&assets)?;
    // MapFixer replaces Maps.defaultMapNames and disables useDefaultFolder,
    // so hidden and planet-specific maps participate in SaveIO map resolution.
    let mut maps = Vec::new();
    for path in paths {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("msav"))
        {
            maps.push(map_io::create_map(&path, false, runtime.version.build)?);
        }
    }
    runtime.maps.builtin_directory = assets.join("maps");
    runtime
        .maps
        .all
        .retain(|map| !map.file.starts_with(&runtime.maps.builtin_directory));
    runtime.maps.all.extend(maps.iter().cloned());
    runtime.maps.all.sort_by(Map::compare_to);
    for mut map in maps {
        let Some(preset) = runtime.sector_presets.all.iter().find(|preset| {
            preset
                .generator
                .as_ref()
                .and_then(|generator| generator.map.as_ref())
                .is_some_and(|source| source.file == map.file)
        }) else {
            continue;
        };
        if preset
            .sector
            .is_some_and(|sector| sector.planet == Planets::SERPULO && sector.id == 263)
        {
            continue;
        }
        let target_name = if preset.require_unlock {
            preset.localized_name.clone()
        } else {
            map.file.file_stem().unwrap().to_str().unwrap().to_owned()
        };
        let hidden = map
            .file
            .strip_prefix(&runtime.maps.builtin_directory)?
            .components()
            .any(|part| part.as_os_str() == "hidden");
        editor.begin_edit_map(&map, runtime.logic.world.block_ref(Blocks::STONE), false);
        let loaded = runtime.load_editor_map(&map.file);
        editor.end_load();
        loaded?;
        if fix_map(&mut runtime, &mut map, target_name, hidden) {
            runtime.write_editor_map(&map)?;
        }
        // HeadlessSetup has no frame loop to collect the previous map's grid.
        runtime.logic.collect_retired();
    }
    Ok(())
}

fn fix_map(runtime: &mut ServerRuntime, map: &mut Map, target: String, hidden: bool) -> bool {
    let name = map.name().to_owned();
    let logic = &mut runtime.logic;
    let rules = &mut logic.state.rules;
    let mut changed = false;
    let blocks = |set: &std::collections::HashSet<mindustry::ctype::ContentRef>| {
        set.iter()
            .map(|reference| logic.world.resolve_block(reference).name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !rules.banned_blocks.is_empty() {
        eprintln!(
            "{name}: Banned blocks found: [{}]",
            blocks(&rules.banned_blocks)
        );
        if hidden {
            rules.banned_blocks.clear();
            changed = true;
        }
    }
    if !rules.banned_units.is_empty() {
        let names = rules
            .banned_units
            .iter()
            .map(|id| logic.units.unit_type(*id).name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!("{name}: Banned units found: [{names}]");
        if hidden {
            rules.banned_units.clear();
            changed = true;
        }
    }
    if rules.infinite_resources {
        eprintln!("{name}: infinite resources enabled!");
        rules.infinite_resources = false;
        changed = true;
    }
    if rules.instant_build {
        eprintln!("{name}: instant building enabled!");
        rules.instant_build = false;
        changed = true;
    }
    let cost = rules.unit_cost(SHARDED);
    let speed = rules.unit_build_speed(SHARDED);
    if !Mathf::equal(cost, 1.0) || !Mathf::equal(speed, 1.0) {
        eprintln!(
            "{name}: unit build speed/cost multipliers are not 1! (Values for cost | build speed: {cost} | {speed})"
        );
    }
    let mut unlocalized = Vec::new();
    let mut typos = Vec::new();
    for reference in rules.objectives.all().iter() {
        let mut objective = reference.borrow_mut();
        if objective.hidden {
            continue;
        }
        let MapObjectiveKind::Timer {
            text: Some(text), ..
        } = &mut objective.kind
        else {
            continue;
        };
        if !text.is_empty() && !text.contains('@') {
            unlocalized.push(format!("'{text}'"));
            if hidden {
                objective.hidden = true;
                changed = true;
            }
        } else if text.trim_matches(|c| c <= ' ') == "@objective.enemyescelating" {
            typos.push(format!("'{text}'"));
            *text = "@objective.enemyescalating".into();
            changed = true;
        }
    }
    if !unlocalized.is_empty() {
        eprintln!("{name}: Unlocalized objectives: {}", unlocalized.join(", "));
    }
    if !typos.is_empty() {
        eprintln!("{name}: Typo in objective: {}", typos.join(", "));
    }
    if !rules.revealed_blocks.is_empty() {
        println!(
            "{name}: Clearing revealed blocks: [{}]",
            blocks(&rules.revealed_blocks)
        );
        rules.revealed_blocks.clear();
        changed = true;
    }
    let processor = logic.world.block_ref(Blocks::WORLD_PROCESSOR);
    let teams = &mut logic.state.teams;
    for team in teams.get_active(rules).to_vec() {
        let buildings = teams.get(team).unwrap().get_buildings(&processor);
        for reference in buildings.iter() {
            let LogicState::Processor(build) =
                &logic.world.processors.states[&reference.id()]
            else {
                unreachable!("World processor owns a LogicBuild")
            };
            let mut prints = false;
            for instruction in &build.executor.instructions {
                let LInstruction::Print { value } = instruction else {
                    continue;
                };
                let value = value.borrow();
                let Some(object) = value.obj() else { continue };
                let text = match object {
                    LogicObject::String(text) => String::from_utf16_lossy(text),
                    LogicObject::Block(block) => logic.world.blocks.resolve(block).name.clone(),
                    LogicObject::Resource(resource) => {
                        LogicObject::resource_name(&logic.world, resource).to_owned()
                    }
                    LogicObject::Content { kind, id } => runtime
                        .content
                        .name(ContentType::ALL[*kind as usize], *id)
                        .unwrap()
                        .to_owned(),
                    LogicObject::Team(id) => Team::get(*id as i32).name.clone(),
                    LogicObject::Access(access) => access.name().to_owned(),
                    LogicObject::Boolean(value) => value.to_string(),
                    _ => format!("{object:?}"),
                };
                if !text.starts_with('@') {
                    println!("{name}: suspicious processor print: {text}");
                    prints = true;
                }
            }
            if prints && hidden {
                let LogicState::Processor(build) =
                    logic.world.processors.states.get_mut(&reference.id()).unwrap()
                else {
                    unreachable!("World processor owns a LogicBuild")
                };
                build.code = build
                    .code
                    .trim_end_matches('\n')
                    .split('\n')
                    .filter(|line| !line.starts_with("message") && !line.starts_with("print"))
                    .collect::<Vec<_>>()
                    .join("\n");
                changed = true;
            }
        }
    }
    if logic.state.wave > 1 {
        eprintln!("{name}: Wave is {}, but should be 1.", logic.state.wave);
        logic.state.wave = 1;
        changed = true;
    }
    if name != target {
        println!("Changed name: '{name}' -> '{target}'");
        map.tags.insert("name".into(), target);
        changed = true;
    }
    if hidden && !rules.attack_mode && rules.win_wave <= 1 {
        eprintln!("{name}: Attack mode not enabled.");
        rules.attack_mode = true;
        changed = true;
    }
    changed
}
