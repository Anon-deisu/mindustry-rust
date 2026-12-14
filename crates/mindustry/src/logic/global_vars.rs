// Source: core/src/mindustry/logic/GlobalVars.java
use super::{LAccess, LVar, LogicObject, VarRef};
use crate::arc::{graphics::Colors, math::Rand};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

mod entries;
pub use entries::{VarEntriesRef, VarEntry, VarEntryRef};

#[derive(Clone)]
pub struct GlobalVars {
    pub logic_fx: super::logic_fx::LogicFxRef,
    pub vars: HashMap<String, VarRef>,
    var_entries: VarEntriesRef,
    wait_var: VarRef,
    pub privileged_names: HashSet<String>,
    pub random: Rc<RefCell<Rand>>,
    pub logic_id_to_content: HashMap<u8, Vec<Option<LogicObject>>>,
    pub content_id_to_logic_id: HashMap<u8, Vec<i32>>,
}
impl GlobalVars {
    pub fn register_sound_constants(
        &mut self,
        sounds: &crate::modding::declared_sounds::DeclaredSounds,
    ) {
        for (name, id) in sounds.logic_sound_constants() {
            let name = format!("@sfx-{name}");
            if !self.vars.contains_key(&name) {
                self.put_number_visible(&name, id as f64, false, true);
            }
        }
    }

    /// Registers the loader's actual content IDs. `exposed` excludes legacy
    /// blocks and internal unit types, the two runtime class checks in Java.
    pub fn register_content(
        &mut self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        exposed: impl Fn(crate::ctype::ContentType, i16) -> bool,
    ) {
        use crate::ctype::ContentType;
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
                    } else if kind == ContentType::Weather {
                        LogicObject::Weather(registry.weather_reference(id as i16))
                    } else if kind == ContentType::Item {
                        LogicObject::Item(registry.item_reference(id as i16))
                    } else if kind == ContentType::Liquid {
                        LogicObject::Liquid(registry.liquid_reference(id as i16))
                    } else if kind == ContentType::Status {
                        LogicObject::Status(registry.status_reference(id as i16))
                    } else if kind == ContentType::Unit {
                        LogicObject::UnitType(registry.unit_reference(id as i16))
                    } else { LogicObject::Content {
                        kind: kind as u8,
                        id: id as i16,
                    }}),
                    false,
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
    ) -> std::io::Result<()> {
        use crate::{ctype::ContentType, io::data::Reads};
        let mut input = Reads::new(reader);
        for kind in [
            ContentType::Block,
            ContentType::Unit,
            ContentType::Item,
            ContentType::Liquid,
        ] {
            let amount = usize::try_from(input.read_i16()?)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            let mut by_logic = vec![None; amount];
            let mut by_content = vec![0; registry.count(kind)];
            self.put_number_visible(&format!("@{}Count", kind.name()), amount as f64, false, false);
            for (index, slot) in by_logic.iter_mut().enumerate() {
                let name = input.read_utf()?;
                if let Some(id) = registry.id(kind, &name) {
                    *slot = Some(if kind == ContentType::Block {
                        LogicObject::Block(blocks.current_ref(id))
                    } else if kind == ContentType::Item {
                        LogicObject::Item(registry.item_reference(id))
                    } else if kind == ContentType::Liquid {
                        LogicObject::Liquid(registry.liquid_reference(id))
                    } else if kind == ContentType::Status {
                        LogicObject::Status(registry.status_reference(id))
                    } else if kind == ContentType::Unit {
                        LogicObject::UnitType(registry.unit_reference(id))
                    } else { LogicObject::Content {
                        kind: kind as u8,
                        id,
                    }});
                    by_content[id as usize] = index as i32;
                }
            }
            self.logic_id_to_content.insert(kind as u8, by_logic);
            self.content_id_to_logic_id.insert(kind as u8, by_content);
        }
        Ok(())
    }
    pub const CTRL_PROCESSOR: i32 = 1;
    pub const CTRL_PLAYER: i32 = 2;
    pub const CTRL_COMMAND: i32 = 3;
    pub fn new(seed: i64) -> Self {
        let mut wait = LVar::new("@wait");
        wait.constant = true;
        wait.isobj = true;
        let wait_var = Rc::new(RefCell::new(wait));
        let mut vars = Self {
            logic_fx: Rc::new(RefCell::new(super::LogicFx::default())),
            vars: HashMap::new(),
            var_entries: Rc::new(RefCell::new(Vec::new())),
            wait_var: wait_var.clone(),
            privileged_names: HashSet::new(),
            random: Rc::new(RefCell::new(Rand::new(seed))),
            logic_id_to_content: HashMap::new(),
            content_id_to_logic_id: HashMap::new(),
        };
        for name in ["sectionProcessor", "@this", "@thisx", "@thisy", "@links", "@ipt", "sectionGeneral"] {
            vars.put_entry_only(name);
        }
        vars.put_object("the end", None, false);
        vars.put_number_visible("false", 0.0, false, false);
        vars.put_number_visible("true", 1.0, false, false);
        vars.put_object("null", None, false);
        vars.put_number_visible("@pi", std::f32::consts::PI as f64, false, false);
        vars.put_number("\u{3c0}", std::f32::consts::PI as f64, false);
        for (name, value) in [
            ("@e", std::f32::consts::E as f64),
            ("@degToRad", (std::f32::consts::PI / 180.0) as f64),
            ("@radToDeg", (180.0 / std::f32::consts::PI) as f64),
        ] {
            vars.put_number_visible(name, value, false, false);
        }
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
            vars.put_number_visible(name, 0.0, false, false);
        }
        vars.vars.insert("@wait".to_owned(), wait_var);
        vars.privileged_names.insert("@wait".to_owned());
        vars.put_entry_only("sectionNetwork");
        for name in ["@server", "@client"] {
            vars.put_number_visible(name, 0.0, true, false);
        }
        for name in ["@clientLocale", "@clientUnit", "@clientName"] {
            vars.put_object_visible(name, None, true, false);
        }
        for name in ["@clientTeam", "@clientMobile", "@clientMusicPlaying"] {
            vars.put_number_visible(name, 0.0, true, false);
        }
        vars.put_object_visible("@clientCurrentMusic", None, true, false);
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
        self.put_number_visible(name, value, privileged, true)
    }
    pub fn put_number_visible(
        &mut self,
        name: &str,
        value: f64,
        privileged: bool,
        hidden: bool,
    ) -> VarRef {
        let mut var = LVar::new(name);
        var.numval = value;
        var.constant = true;
        self.insert(name, var, privileged, hidden)
    }
    pub fn put_object(
        &mut self,
        name: &str,
        value: Option<LogicObject>,
        privileged: bool,
    ) -> VarRef {
        self.put_object_visible(name, value, privileged, true)
    }
    pub fn put_object_visible(
        &mut self,
        name: &str,
        value: Option<LogicObject>,
        privileged: bool,
        hidden: bool,
    ) -> VarRef {
        let mut var = LVar::new(name);
        var.objval = value;
        var.isobj = true;
        var.constant = true;
        self.insert(name, var, privileged, hidden)
    }
    fn insert(&mut self, name: &str, var: LVar, privileged: bool, hidden: bool) -> VarRef {
        if let Some(existing) = self.vars.get(name) {
            return existing.clone();
        }
        let var = Rc::new(RefCell::new(var));
        self.vars.insert(name.to_owned(), var.clone());
        if privileged {
            self.privileged_names.insert(name.to_owned());
        }
        if !hidden {
            self.var_entries.borrow_mut().push(Some(Rc::new(RefCell::new(VarEntry {
                name: Some(name.to_owned()),
                description: Some(String::new()),
                icon: Some(String::new()),
                privileged,
            }))));
        }
        var
    }
    pub fn wait_var(&self) -> VarRef {
        self.wait_var.clone()
    }
    pub fn get(&self, name: &str, privileged: bool) -> Option<VarRef> {
        if !privileged && self.privileged_names.contains(name) {
            self.vars.get("null").cloned()
        } else {
            self.vars.get(name).cloned()
        }
    }
    pub fn update(
        &self,
        state: &crate::game::GameState,
        world: &crate::core::World,
        players: &crate::entities::PlayerWorld,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) {
        self.update_time(state.tick, state.wave, state.wavetime, world.width(), world.height());
        self.vars["@server"].borrow_mut().numval =
            (services.net.server() || !services.net.active()) as u8 as f64;
        self.vars["@client"].borrow_mut().numval = services.net.client() as u8 as f64;

        if let Some(id) = services.local_player_id {
            let player = players.player(id);
            self.vars["@clientLocale"].borrow_mut().objval = Some(LogicObject::string(&player.locale));
            self.vars["@clientUnit"].borrow_mut().objval = player.unit.clone().map(LogicObject::Unit);
            self.vars["@clientName"].borrow_mut().objval = player.name.as_deref().map(LogicObject::string);
            self.vars["@clientTeam"].borrow_mut().numval = player.team as f64;
            self.vars["@clientMobile"].borrow_mut().numval = services.logic_text.mobile as u8 as f64;

            let (playing, current) = services.sound.as_deref_mut().unwrap()
                .music_control().unwrap().logic_music_state(&state.data);
            self.vars["@clientMusicPlaying"].borrow_mut().numval = playing as u8 as f64;
            self.vars["@clientCurrentMusic"].borrow_mut().objval =
                current.map(|name| LogicObject::String(name.into()));
        }
    }
    pub fn update_time(&self, tick: f64, wave: i32, wave_time: f32, width: i32, height: i32) {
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
            self.vars[name].borrow_mut().numval = value;
        }
    }
    pub fn lookup_content(&self, kind: u8, id: i32) -> Option<LogicObject> {
        if kind == 15 {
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
