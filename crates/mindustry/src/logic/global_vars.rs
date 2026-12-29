// Source: core/src/mindustry/logic/GlobalVars.java
use super::{LAccess, LVar, LogicObject, VarRef};
use crate::arc::{graphics::Colors, math::Rand};
use crate::ctype::ContentType;
use crate::type_::{Item, Liquid};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub enum GlobalValue {
    Number(f64),
    Object(Option<LogicObject>),
}

/// Documentation is ordered separately from the symbol table. In particular,
/// processor-local names can be documented without becoming global constants.
#[derive(Clone, Debug, Default)]
pub struct VarEntry {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub privileged: bool,
}

/// Control's platform and sound state. Player fields are read directly from
/// PlayerWorld when Logic.update or LogicFilter.apply publishes the globals.
#[derive(Default)]
pub struct ClientControl {
    pub mobile: bool,
    pub music_playing: bool,
    pub current_music: Option<String>,
}

#[derive(Clone)]
pub struct GlobalVars {
    pub logic_fx: super::logic_fx::LogicFxRef,
    pub vars: HashMap<String, VarRef>,
    // The update loop keeps the LVars returned by init, independent of
    // subsequent removals or replacements in the public symbol table.
    bound: Rc<HashMap<&'static str, VarRef>>,
    pub entries: Rc<RefCell<Vec<VarEntry>>>,
    pub privileged_names: HashSet<String>,
    pub random: Rc<RefCell<Rand>>,
    pub logic_id_to_content: HashMap<u8, Rc<[Option<LogicObject>]>>,
    pub content_id_to_logic_id: HashMap<u8, Rc<[i32]>>,
}
impl GlobalVars {
    pub const LOOKABLE_CONTENT: [ContentType; 5] = [
        ContentType::Block,
        ContentType::Unit,
        ContentType::Item,
        ContentType::Liquid,
        ContentType::Team,
    ];
    pub const WRITABLE_LOOKABLE_CONTENT: [ContentType; 4] = [
        ContentType::Block,
        ContentType::Unit,
        ContentType::Item,
        ContentType::Liquid,
    ];
    /// Registers the loader's actual content IDs. `exposed` excludes legacy
    /// blocks and internal unit types, the two runtime class checks in Java.
    pub fn register_content(
        &mut self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        items: &[Item],
        liquids: &[Liquid],
        exposed: impl Fn(crate::ctype::ContentType, i16) -> bool,
    ) {
        for team in crate::game::Team::base_teams() {
            self.put_object(
                &format!("@{}", team.name),
                Some(LogicObject::Team(team.id)),
                false,
            );
        }
        for kind in [
            ContentType::Item,
            ContentType::Liquid,
            ContentType::Block,
            ContentType::Unit,
            ContentType::Weather,
            ContentType::Status,
        ] {
            for (id, name) in registry.names(kind).iter().enumerate() {
                if kind == ContentType::Block && registry.id(ContentType::Item, name).is_some() {
                    continue;
                }
                if matches!(kind, ContentType::Block | ContentType::Unit)
                    && !exposed(kind, id as i16)
                {
                    continue;
                }
                let symbol = if kind == ContentType::Status {
                    format!("@status-{name}")
                } else {
                    format!("@{name}")
                };
                self.put_object(
                    &symbol,
                    Some(if kind == ContentType::Block {
                        LogicObject::Block(blocks.current_ref(id as i16))
                    } else {
                        LogicObject::from_content(kind, id as i16, items, liquids)
                    }),
                    false,
                );
            }
        }
    }
    /// ContentLoader.init invokes this after the content postInit pass. The
    /// generated file is internal, not a mod FileTree override.
    pub fn init_logic_ids(
        &mut self,
        assets: &std::path::Path,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        items: &[Item],
        liquids: &[Liquid],
    ) {
        let path = assets.join("logicids.dat");
        if path.exists() {
            if let Err(error) = std::fs::read(&path)
                .and_then(|data| self.load_logic_ids(data.as_slice(), registry, blocks, items, liquids))
            {
                crate::arc::util::log::error!(
                    "Error reading logic ID mapping '{}': {error}",
                    path.display()
                );
            }
        }
    }

    /// Loads the official generated logicids.dat ordering, which is independent
    /// of the content loader's numeric IDs.
    pub fn load_logic_ids(
        &mut self,
        reader: impl std::io::Read,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        items: &[Item],
        liquids: &[Liquid],
    ) -> std::io::Result<()> {
        use crate::io::data::Reads;
        let mut input = Reads::new(reader);
        for kind in Self::WRITABLE_LOOKABLE_CONTENT {
            let amount = usize::try_from(input.read_i16()?)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            let mut by_logic = vec![None; amount];
            let mut by_content = vec![0; registry.count(kind)];
            self.put_entry(
                &format!("@{}Count", kind.name()),
                GlobalValue::Number(amount as f64),
                false,
            );
            for (index, slot) in by_logic.iter_mut().enumerate() {
                let name = input.read_utf()?;
                if let Some(id) = registry.id(kind, &name) {
                    *slot = Some(if kind == ContentType::Block {
                        LogicObject::Block(blocks.current_ref(id))
                    } else {
                        LogicObject::from_content(kind, id, items, liquids)
                    });
                    by_content[id as usize] = index as i32;
                }
            }
            // Processors clone the global facade while running. The immutable
            // ID tables, like the VarRef handles, belong to the application.
            self.logic_id_to_content.insert(kind as u8, by_logic.into());
            self.content_id_to_logic_id
                .insert(kind as u8, by_content.into());
        }
        Ok(())
    }
    pub const CTRL_PROCESSOR: i32 = 1;
    pub const CTRL_PLAYER: i32 = 2;
    pub const CTRL_COMMAND: i32 = 3;
    pub fn new(seed: i64) -> Self {
        let mut vars = Self {
            logic_fx: Rc::new(RefCell::new(super::LogicFx::default())),
            vars: HashMap::new(),
            bound: Default::default(),
            entries: Default::default(),
            privileged_names: HashSet::new(),
            random: Rc::new(RefCell::new(Rand::new(seed))),
            logic_id_to_content: HashMap::new(),
            content_id_to_logic_id: HashMap::new(),
        };
        for name in [
            "sectionProcessor",
            "@this",
            "@thisx",
            "@thisy",
            "@links",
            "@ipt",
            "sectionGeneral",
        ] {
            vars.put_entry_only(name);
        }
        vars.put_object("the end", None, false);
        vars.put_entry("false", GlobalValue::Number(0.0), false);
        vars.put_entry("true", GlobalValue::Number(1.0), false);
        vars.put_object("null", None, false);
        vars.put_entry("@pi", GlobalValue::Number(std::f32::consts::PI as f64), false);
        vars.put_number("π", std::f32::consts::PI as f64, false);
        for (name, value) in [
            ("@e", std::f32::consts::E as f64),
            ("@degToRad", (std::f32::consts::PI / 180.0) as f64),
            ("@radToDeg", (180.0 / std::f32::consts::PI) as f64),
        ] {
            vars.put_entry(name, GlobalValue::Number(value), false);
        }
        let mut bound = HashMap::new();
        vars.put_entry_only("sectionMap");
        for name in [
            "@time",
            "@tick",
            "@second",
            "@minute",
            "@waveNumber",
            "@waveTime",
            "@mapw",
            "@maph",
        ] {
            bound.insert(name, vars.put_entry(name, GlobalValue::Number(0.0), false));
        }
        bound.insert("@wait", vars.put_object("@wait", None, true));
        vars.put_entry_only("sectionNetwork");
        for (name, value) in [
            ("@server", GlobalValue::Number(0.0)),
            ("@client", GlobalValue::Number(0.0)),
            ("@clientLocale", GlobalValue::Object(None)),
            ("@clientUnit", GlobalValue::Object(None)),
            ("@clientName", GlobalValue::Object(None)),
            ("@clientTeam", GlobalValue::Number(0.0)),
            ("@clientMobile", GlobalValue::Number(0.0)),
            ("@clientMusicPlaying", GlobalValue::Number(0.0)),
            ("@clientCurrentMusic", GlobalValue::Object(None)),
        ] {
            bound.insert(name, vars.put_entry(name, value, true));
        }
        vars.bound = Rc::new(bound);
        for (name, value) in [
            ("@ctrlProcessor", Self::CTRL_PROCESSOR),
            ("@ctrlPlayer", Self::CTRL_PLAYER),
            ("@ctrlCommand", Self::CTRL_COMMAND),
        ] {
            vars.put_number(name, value as f64, false);
        }
        for access in LAccess::ALL {
            vars.put_object(
                &format!("@{}", access.name()),
                Some(LogicObject::Access(*access)),
                false,
            );
        }
        for (name, value) in super::l_statement::ALIGNS {
            vars.put_number(&format!("@{name}"), *value as f64, false);
        }
        let colors = Colors::get_colors().entries().to_vec();
        for (name, color) in colors {
            let first = name.chars().next().unwrap();
            if !first.is_uppercase() {
                let capitalized = format!("{}{}", first.to_uppercase(), &name[first.len_utf8()..]);
                vars.put_number(
                    &format!("@color{capitalized}"),
                    color.to_double_bits(),
                    false,
                );
            }
        }
        vars.put_entry_only("sectionLookup");
        vars
    }
    pub fn put_number(&mut self, name: &str, value: f64, privileged: bool) -> VarRef {
        self.put(name, GlobalValue::Number(value), privileged, true)
    }
    pub fn put_object(
        &mut self,
        name: &str,
        value: Option<LogicObject>,
        privileged: bool,
    ) -> VarRef {
        self.put(name, GlobalValue::Object(value), privileged, true)
    }
    pub fn put_entry(&mut self, name: &str, value: GlobalValue, privileged: bool) -> VarRef {
        self.put(name, value, privileged, false)
    }
    pub fn put_entry_only(&mut self, name: &str) {
        self.entries.borrow_mut().push(VarEntry {
            name: name.into(),
            ..Default::default()
        });
    }
    pub fn put(
        &mut self,
        name: &str,
        value: GlobalValue,
        privileged: bool,
        hidden: bool,
    ) -> VarRef {
        if let Some(existing) = self.vars.get(name) {
            return existing.clone();
        }
        let mut var = LVar::new(name);
        var.constant = true;
        match value {
            GlobalValue::Number(value) => var.numval = value,
            GlobalValue::Object(value) => var.setconst(value),
        }
        let var = Rc::new(RefCell::new(var));
        self.vars.insert(name.to_owned(), var.clone());
        if privileged {
            self.privileged_names.insert(name.to_owned());
        }
        if !hidden {
            self.entries.borrow_mut().push(VarEntry {
                name: name.into(),
                privileged,
                ..Default::default()
            });
        }
        var
    }
    pub fn set(&self, name: &str, value: f64) {
        self.vars[name].borrow_mut().numval = value;
    }
    pub fn remove_var(&mut self, var: &VarRef) {
        let name = &var.borrow().name;
        if self.vars.get(name).is_some_and(|v| Rc::ptr_eq(v, var)) {
            self.vars.remove(name);
        }
    }
    pub fn remove(&mut self, name: &str) {
        self.vars.remove(name);
    }
    pub fn wait_var(&self) -> VarRef {
        self.bound["@wait"].clone()
    }
    pub fn get(&self, name: &str, privileged: bool) -> Option<VarRef> {
        if !privileged && self.privileged_names.contains(name) {
            self.vars.get("null").cloned()
        } else {
            self.vars.get(name).cloned()
        }
    }
    pub fn update(
        &mut self,
        state: &crate::game::GameState,
        width: i32,
        height: i32,
        client: bool,
        player: Option<&crate::entities::comp::Player>,
        control: &ClientControl,
    ) {
        self.update_time(state.tick, state.wave, state.wavetime, width, height);
        self.update_network(client);
        if let Some(player) = player {
            self.bound["@clientLocale"].borrow_mut().objval =
                Some(LogicObject::string(&player.locale));
            self.bound["@clientUnit"].borrow_mut().objval =
                player.unit.clone().map(LogicObject::Unit);
            self.bound["@clientName"].borrow_mut().objval =
                player.name.as_deref().map(LogicObject::string);
            self.bound["@clientTeam"].borrow_mut().numval = f64::from(player.team);
            self.bound["@clientMobile"].borrow_mut().numval = f64::from(control.mobile);
            self.bound["@clientMusicPlaying"].borrow_mut().numval = f64::from(control.music_playing);
            self.bound["@clientCurrentMusic"].borrow_mut().objval =
                control.current_music.as_deref().map(LogicObject::string);
        }
    }
    pub fn update_time(&mut self, tick: f64, wave: i32, wave_time: f32, width: i32, height: i32) {
        for (name, value) in [
            ("@time", tick / 60.0 * 1000.0),
            ("@tick", tick),
            ("@second", tick / 60.0),
            ("@minute", tick / 60.0 / 60.0),
            ("@waveNumber", wave as f64),
            ("@waveTime", (wave_time / 60.0) as f64),
            ("@mapw", width as f64),
            ("@maph", height as f64),
        ] {
            self.bound[name].borrow_mut().numval = value;
        }
    }

    /// Refreshes the network flags that are exposed to logic as `@server` and
    /// `@client`.  Offline sessions have no client connection and therefore
    /// use the same server-side value as a dedicated server.
    pub fn update_network(&mut self, client: bool) {
        self.bound["@server"].borrow_mut().numval = f64::from(!client);
        self.bound["@client"].borrow_mut().numval = f64::from(client);
    }
    pub fn lookup_content(&self, kind: u8, id: i32) -> Option<LogicObject> {
        if kind == ContentType::Team as u8 {
            return if (0..256).contains(&id) {
                Some(LogicObject::Team(id as u8))
            } else {
                None
            };
        }
        if id < 0 {
            return None;
        }
        self.logic_id_to_content
            .get(&kind)
            .and_then(|list| list.get(id as usize))
            .cloned()
            .flatten()
    }
    pub fn lookup_logic_id(&self, kind: u8, id: i16) -> i32 {
        if id < 0 {
            return -1;
        }
        match self
            .content_id_to_logic_id
            .get(&kind)
            .and_then(|list| list.get(id as usize))
        {
            Some(id) => *id,
            None => -1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        content::{Blocks, Items, Liquids, UnitTypes},
        core::{
            ContentLoader, Logic, State, Version,
            net_client::NetClient,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
        },
        ctype::ContentType,
        entities::{Unit, comp::Player},
        game::{GameState, Universe},
        io::data::Writes,
        logic::LAssembler,
        maps::filters::LogicFilter,
        modding::{
            data::PatchAsset,
            data_patcher::{DataPatcher, PatchContext},
            mods::{ModLoadOptions, Mods},
        },
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::UnitType,
        world::blocks::logic::runtime::LogicRuntime,
    };

    #[test]
    fn lookup_and_sensor_use_generated_ids_in_map_logic() -> std::io::Result<()> {
        let mut loader = ContentLoader::new();
        let base = loader.create_base_content().unwrap();
        let mut logic = Logic::new(
            base.world,
            base.statuses,
            loader.registry.count(ContentType::Unit),
        );
        logic.world.resize(8, 6);
        logic.weather.definitions = loader.weather_defs;
        let mod_root =
            std::env::temp_dir().join(format!("mod-weather-logic-{}", uuid::Uuid::new_v4()));
        let mod_folder = mod_root.join("mods/weather-owner");
        std::fs::create_dir_all(mod_folder.join("content/weather"))?;
        std::fs::write(mod_folder.join("mod.json"), r#"{"name":"weather-owner"}"#)?;
        std::fs::write(
            mod_folder.join("content/weather/storm.json"),
            r#"{"type":"ParticleWeather","duration":4321,"density":1700}"#,
        )?;
        let mut mods = Mods::new(mod_root.join("mods"), mod_root.join("cache"));
        let mut settings = Settings::new();
        let loaded = mods.load(
            &mut settings,
            &ModLoadOptions {
                version: &Version::custom(),
                headless: true,
                failed_to_launch: false,
                skip_mod_code: false,
                workshop_files: &[],
            },
        )?;
        assert!(loaded.failures.is_empty(), "{loaded:?}");
        let loaded_content = mods.prepare_content_with_bundle(
            &mut logic.world,
            None,
            &mut loader.registry,
            None,
            Some(&mut logic.combat),
            &mut logic.weather,
        )?;
        assert!(loaded_content.failures.is_empty(), "{loaded_content:?}");
        let weather_id = loader
            .registry
            .id(ContentType::Weather, "weather-owner-storm")
            .unwrap();
        assert_eq!(weather_id as usize, 6);
        assert_eq!(
            logic.weather.definitions[weather_id as usize].id,
            weather_id
        );
        assert_eq!(
            logic.weather.definitions[weather_id as usize].duration,
            4321.0
        );
        assert_eq!(
            loader.registry.name(ContentType::Weather, weather_id),
            Some(logic.weather.definitions[weather_id as usize].name.as_str())
        );
        // Prefixes of the four generated logicids.dat sections. Multi-press
        // and cyanogen have different loader and logic ordinals.
        let mut data = Writes::new(Vec::new());
        for names in [
            &["graphite-press", "multi-press"][..],
            &["dagger", "mace"],
            &["copper", "lead", "metaglass", "graphite"],
            &[
                "water",
                "slag",
                "oil",
                "cryofluid",
                "neoplasm",
                "hydrogen",
                "ozone",
                "cyanogen",
            ],
        ] {
            data.write_i16(names.len() as i16)?;
            for name in names {
                data.write_utf(name)?;
            }
        }
        let globals = &mut logic.world.processors.globals;
        let block = globals.get("@multi-press", false).unwrap();
        globals.load_logic_ids(
            data.get_ref().as_slice(),
            &loader.registry,
            &logic.world.blocks,
            &logic.world.items,
            &logic.world.liquids,
        )?;
        assert!(Rc::ptr_eq(&block, &globals.vars["@multi-press"]));
        for (name, count) in [
            ("@blockCount", 2),
            ("@unitCount", 2),
            ("@itemCount", 4),
            ("@liquidCount", 8),
        ] {
            assert_eq!(globals.get(name, false).unwrap().borrow().numi(), count);
        }
        assert_eq!(globals.lookup_content(ContentType::Block as u8, 2), None);
        assert_eq!(globals.lookup_logic_id(ContentType::Item as u8, -1), -1);

        let mut client = NetClient::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut Net::default(),
            net_server: &mut NetServer::new(Administration::load(&settings)?, true),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, logic.world.items.len()),
            registry: &loader.registry,
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        let filter = LogicFilter {
            code: Some(
                "lookup block b 1\nsensor bid b @id\nlookup liquid l 7\nsensor lid l @id\n\
                 lookup unit u 1\nlookup item i 3\nset w @mapw\nset server @server\n\
                 weathersense before @rain\nweatherset @rain true\nweathersense raining @rain\n\
                 weathersense storm-before @weather-owner-storm\n\
                 weatherset @weather-owner-storm true\n\
                 weathersense storm-active @weather-owner-storm"
                    .into(),
            ),
            looping: false,
        };
        let executor = LogicRuntime::run_map_filter(
            &filter,
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
            crate::core::logic::ScriptFrame {
                weather: &mut logic.weather,
                time: &logic.time,
                events: &mut logic.events,
                mouse_world: logic.script_mouse_world,
            },
            &mut frame,
            1.0,
        )
        .unwrap()
        .unwrap();
        let var = |name| executor.optional_var_named(name).unwrap();
        assert_eq!(
            var("b").borrow().objval,
            Some(LogicObject::Block(
                logic.world.block_ref(Blocks::MULTI_PRESS)
            ))
        );
        for (name, expected) in [
            ("l", LogicObject::Resource(logic.world.liquids[Liquids::CYANOGEN as usize].reference())),
            ("u", LogicObject::Content { kind: ContentType::Unit as u8, id: UnitTypes::MACE }),
            ("i", LogicObject::Resource(logic.world.items[Items::GRAPHITE as usize].reference())),
        ] {
            assert_eq!(var(name).borrow().objval, Some(expected));
        }
        assert_eq!(var("bid").borrow().numi(), 1);
        assert_eq!(var("lid").borrow().numi(), 7);
        assert_eq!(var("w").borrow().numi(), 8);
        assert_eq!(var("server").borrow().numi(), 1);
        assert!(!var("before").borrow().bool());
        assert!(var("raining").borrow().bool());
        assert!(!var("storm-before").borrow().bool());
        assert!(var("storm-active").borrow().bool());
        assert!(logic.weather.is_active(crate::content::Weathers::RAIN));
        assert!(logic.weather.is_active(weather_id));
        assert!(
            logic.world.processors.globals.vars["@clientName"]
                .borrow()
                .obj()
                .is_none()
        );

        // The frame publishes globals before the wave countdown and before
        // entity updates. A paused frame leaves the same operands untouched.
        let id = logic.players.create();
        logic.players.player_mut(id).name = Some("local".into());
        services.local_player_id = Some(id);
        services.net.set_client_connected();
        services.net_client = Some(&mut client);
        services.headless = false;
        logic.state.set(State::Playing, |_, _| {});
        logic.state.rules.waves = true;
        logic.state.wavetime = 120.0;
        logic.update(1.0 / 60.0, &mut services, None)?;
        let vars = &logic.world.processors.globals.vars;
        assert_eq!(vars["@waveTime"].borrow().num(), 2.0);
        assert_eq!(logic.state.wavetime, 119.0);
        assert_eq!(vars["@tick"].borrow().num(), 1.0);
        assert!(vars["@client"].borrow().bool());
        let name = vars["@clientName"].clone();
        assert_eq!(name.borrow().objval, Some(LogicObject::string("local")));
        logic.players.player_mut(id).name = None;
        logic.state.set(State::Paused, |_, _| {});
        logic.update(1.0 / 60.0, &mut services, None)?;
        assert_eq!(name.borrow().objval, Some(LogicObject::string("local")));
        let active_id = logic.weather.instance(weather_id).unwrap().id;
        let original_weather_count = logic.weather.definitions.len();
        let mut planets = crate::content::Planets { all: Vec::new() };
        let mut presets = crate::content::SectorPresets {
            all: Vec::new(),
            submissions: Default::default(),
        };
        let mut patcher = DataPatcher::default();
        let mut patches = vec![PatchAsset::new(
            "weather.weather-owner-storm.duration: 9999".into(),
            || "weather-owner-patch".into(),
        )];
        {
            let mut context = PatchContext::from_logic(
                &mut logic,
                &mut loader.registry,
                (&mut planets, &mut presets),
                true,
            );
            let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
            assert_eq!(report.assignments, 1, "{report:?}");
            assert_eq!(
                context.weather.as_deref().unwrap().definitions[weather_id as usize].duration,
                9999.0
            );
            patcher.unapply(&mut context).unwrap();
        }
        assert_eq!(logic.weather.definitions.len(), original_weather_count);
        assert_eq!(
            logic.weather.definitions[weather_id as usize].id,
            weather_id
        );
        assert_eq!(
            logic.weather.definitions[weather_id as usize].duration,
            4321.0
        );
        assert_eq!(logic.weather.instance(weather_id).unwrap().id, active_id);
        assert!(logic.weather.is_active(weather_id));
        std::fs::remove_dir_all(mod_root)?;
        Ok(())
    }

    #[test]
    fn existing_privileged_operands_follow_the_local_player_and_control() {
        let mut globals = GlobalVars::new(1);
        let mut privileged = LAssembler::new(true, &globals);
        let mut normal = LAssembler::new(false, &globals);
        let mut player = Player::new(1);
        let mut unit = Unit::new(2, &UnitType::new(0, "dagger"), 3);
        player.locale = "zh_CN".into();
        player.name = Some("[red]玩家".into());
        player.team = 3;
        player.unit = Some(unit.unit_ref());
        let control = ClientControl {
            mobile: true,
            music_playing: true,
            current_music: Some("dp-track_1".into()),
        };
        let state = GameState::default();
        globals.update(&state, 5, 3, true, Some(&player), &control);
        unit.set_id(22);
        for (name, value) in [
            ("@clientLocale", LogicObject::string("zh_CN")),
            ("@clientUnit", LogicObject::Unit(unit.unit_ref())),
            ("@clientName", LogicObject::string("[red]玩家")),
            ("@clientCurrentMusic", LogicObject::string("dp-track_1")),
        ] {
            assert_eq!(privileged.var(name).borrow().obj(), Some(&value));
            assert!(Rc::ptr_eq(&normal.var(name), &globals.vars["null"]));
        }
        for (name, value) in [
            ("@client", 1),
            ("@server", 0),
            ("@clientTeam", 3),
            ("@clientMobile", 1),
            ("@clientMusicPlaying", 1),
        ] {
            assert_eq!(privileged.var(name).borrow().numi(), value);
            assert!(Rc::ptr_eq(&normal.var(name), &globals.vars["null"]));
        }
        player.name = None;
        player.unit = None;
        player.team = 1;
        globals.update(
            &state,
            5,
            3,
            false,
            Some(&player),
            &ClientControl::default(),
        );
        for name in ["@clientUnit", "@clientName", "@clientCurrentMusic"] {
            assert!(privileged.var(name).borrow().obj().is_none());
        }
        assert_eq!(privileged.var("@clientTeam").borrow().numi(), 1);
        assert!(!privileged.var("@clientMusicPlaying").borrow().bool());
        assert!(privileged.var("@server").borrow().bool());
    }
}
