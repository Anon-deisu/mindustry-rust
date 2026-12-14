// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/core/FileTree.java
//! One shared declaration graph owned by Logic and the native asset host.
//! Field strings are registry bindings, never encoded RandomSound children.
use crate::io::json_reader::Jval;
use std::{cell::{Ref, RefCell}, collections::HashMap, rc::Rc};

#[derive(Debug)]
pub enum ContentSoundKind {
    Named(String),
    Random(SoundChildren),
}

#[derive(Debug)]
pub struct SoundChildren {
    objects: Rc<[crate::audio::SoundId]>,
}

impl SoundChildren {
    pub fn ids(&self) -> &[crate::audio::SoundId] {
        &self.objects
    }
}

#[derive(Debug)]
pub struct ContentSoundRequest {
    pub binding: String,
    pub sound_id: crate::audio::SoundId,
    pub kind: ContentSoundKind,
}

#[derive(Debug)]
struct SoundDeclarations {
    music: Option<std::rc::Weak<RefCell<dyn ContentMusic>>>,
    requests: Vec<Rc<ContentSoundRequest>>,
    by_binding: HashMap<String, Rc<ContentSoundRequest>>,
    loaded_names: HashMap<String, crate::audio::SoundId>,
    registered_sounds: HashMap<i32, crate::audio::SoundId>,
    sound_registry_ids: HashMap<crate::audio::SoundId, i32>,
    file_names: HashMap<String, Rc<ContentSoundRequest>>,
    next_random: usize,
    next_sound: crate::audio::SoundId,
    random_by_id: HashMap<crate::audio::SoundId, Rc<ContentSoundRequest>>,
}

impl Default for SoundDeclarations {
    fn default() -> Self {
        Self {
            music: None,
            requests: Vec::new(),
            by_binding: HashMap::new(),
            loaded_names: [("none".into(), -1), ("unset".into(), -2)].into(),
            registered_sounds: HashMap::new(),
            sound_registry_ids: HashMap::new(),
            file_names: HashMap::new(),
            next_random: 0,
            next_sound: -3,
            random_by_id: HashMap::new(),
        }
    }
}

/// The client lends the same music objects used by its existing audio host.
pub trait ContentMusic {
    fn generated(&self, name: &str) -> Option<crate::audio::MusicId>;
    fn loaded(&self, name: &str) -> Option<crate::audio::MusicId>;
    fn request(&mut self, name: &str) -> crate::audio::MusicId;
    fn empty(&mut self) -> crate::audio::MusicId;
}

#[derive(Clone, Default, Debug)]
pub struct DeclaredSounds(Rc<RefCell<SoundDeclarations>>);

impl DeclaredSounds {
    pub fn bind_music(&self, music: Rc<RefCell<dyn ContentMusic>>) {
        self.0.borrow_mut().music = Some(Rc::downgrade(&music));
    }

    fn music(&self) -> Rc<RefCell<dyn ContentMusic>> {
        self.0.borrow().music.as_ref().unwrap().upgrade().unwrap()
    }

    pub fn generated_music(&self, name: &str) -> crate::audio::MusicId {
        self.music().borrow().generated(name).unwrap()
    }

    pub(super) fn read_music(
        &self, value: &Jval, headless: bool, allow_asset_loading: bool, warnings: &mut Vec<String>,
    ) -> Result<Option<crate::audio::MusicId>, String> {
        if headless {
            return Ok(None);
        }
        let name = super::patch_fields::string(value)?;
        let owner = self.music();
        let mut music = owner.borrow_mut();
        if let Some(id) = music.generated(&name) {
            return Ok(Some(id));
        }
        for candidate in [format!("{name}.ogg"), format!("{name}.mp3"), name.clone()] {
            if let Some(id) = music.loaded(&candidate) {
                return Ok(Some(id));
            }
        }
        if allow_asset_loading {
            Ok(Some(music.request(&name)))
        } else {
            warnings.push(format!("Music not found: {name}"));
            Ok(Some(music.empty()))
        }
    }

    pub fn register_sound(&self, sound: crate::audio::SoundId, id: i32) {
        let mut state = self.0.borrow_mut();
        state.registered_sounds.insert(id, sound);
        state.sound_registry_ids.insert(sound, id);
    }
    pub fn unregister_sound(&self, sound: crate::audio::SoundId) {
        let mut state = self.0.borrow_mut();
        // Generated Sounds.unregisterSound uses ObjectIntMap.get's zero
        // default and deliberately leaves registry entry zero unchanged.
        let id = state.sound_registry_ids.get(&sound).copied().unwrap_or(0);
        if id != 0 {
            state.sound_registry_ids.remove(&sound);
            state.registered_sounds.remove(&id);
        }
    }
    pub fn sound_from_registry(&self, id: i32) -> crate::audio::SoundId {
        self.0.borrow().registered_sounds.get(&id).copied().unwrap_or(-1)
    }
    pub fn registered_sound_id(&self, sound: crate::audio::SoundId) -> i32 {
        self.0.borrow().sound_registry_ids.get(&sound).copied().unwrap_or(-1)
    }

    /// Sound constants exposed to logic processors by GlobalVars.init.
    pub fn logic_sound_constants(&self) -> Vec<(String, i32)> {
        let state = self.0.borrow();
        state
            .loaded_names
            .iter()
            .filter_map(|(name, sound)| {
                if name.contains('/') || name.contains('\\') {
                    return None;
                }
                state
                    .sound_registry_ids
                    .get(sound)
                    .map(|id| (name.clone(), *id))
            })
            .collect()
    }

    /// Capture the actual Sound object when its reference is first assigned or
    /// a SoundLoop is constructed. Device loading later fills this same ID.
    pub fn reference(&self, name: &str) -> crate::audio::SoundId {
        let mut state = self.0.borrow_mut();
        if let Some(id) = state.by_binding.get(name).map(|request| request.sound_id)
            .or_else(|| state.loaded_names.get(name).copied())
        {
            return id;
        }
        let id = state.next_sound;
        state.next_sound -= 1;
        let request = Rc::new(ContentSoundRequest {
            binding: name.to_owned(),
            sound_id: id,
            kind: ContentSoundKind::Named(name.to_owned()),
        });
        state.by_binding.insert(name.to_owned(), request.clone());
        state.requests.push(request);
        id
    }

    /// Capture a binding for an existing Sound object without allocating a
    /// replacement object or translating it through the generated wire ID.
    pub fn binding_for_reference(&self, sound: crate::audio::SoundId) -> String {
        let mut state = self.0.borrow_mut();
        if let Some(request) = state.requests.iter().find(|request| request.sound_id == sound) {
            return request.binding.clone();
        }
        let binding = format!("@declared-sound-object:{sound}");
        if state.by_binding.contains_key(&binding) { return binding; }
        let name = state.loaded_names.iter().filter(|(_, id)| **id == sound)
            .map(|(name, _)| name).min().unwrap().clone();
        let request = Rc::new(ContentSoundRequest {
            binding: binding.clone(), sound_id: sound, kind: ContentSoundKind::Named(name),
        });
        state.by_binding.insert(binding.clone(), request);
        binding
    }

    pub fn requests(&self) -> Ref<'_, [Rc<ContentSoundRequest>]> {
        Ref::map(self.0.borrow(), |state| state.requests.as_slice())
    }

    pub fn request(&self, binding: &str) -> Option<Rc<ContentSoundRequest>> {
        self.0.borrow().by_binding.get(binding).cloned()
    }

    /// Native FileTree and DataAudioLoader allocate from this same object-ID
    /// sequence; generated network registry IDs remain a different namespace.
    pub fn allocate_sound_id(&self) -> crate::audio::SoundId {
        let mut state = self.0.borrow_mut();
        let id = state.next_sound;
        state.next_sound -= 1;
        id
    }

    pub fn sound_id(&self, binding: &str) -> Option<crate::audio::SoundId> {
        self.0.borrow().by_binding.get(binding).map(|request| request.sound_id)
    }

    /// Resolve at the original Sound-reference capture point, such as a
    /// SoundLoop constructor. Subsequent name changes do not change that ID.
    pub fn loaded_sound_id(&self, name: &str) -> Option<crate::audio::SoundId> {
        let state = self.0.borrow();
        state.by_binding.get(name).map(|request| request.sound_id)
            .or_else(|| state.loaded_names.get(name).copied())
    }

    pub fn random(&self, id: crate::audio::SoundId) -> Option<Rc<ContentSoundRequest>> {
        self.0.borrow().random_by_id.get(&id).cloned()
    }

    pub fn bind_loaded_name(&self, name: &str, sound: crate::audio::SoundId) {
        self.0.borrow_mut().loaded_names.insert(name.to_owned(), sound);
    }

    pub fn remove_loaded_name(&self, name: &str) {
        self.0.borrow_mut().loaded_names.remove(name);
    }

    pub fn read(
        &self,
        value: &Jval,
        headless: bool,
        allow_asset_loading: bool,
        loaded_names: &std::collections::HashSet<String>,
        warnings: &mut Vec<String>,
    ) -> Result<String, String> {
        // The original array rule runs before the headless scalar shortcut.
        if let Jval::Array(values) = value {
            let mut children = Vec::with_capacity(values.len());
            for value in values {
                children.push(self.read(value, headless, allow_asset_loading, loaded_names, warnings)?);
            }
            let mut state = self.0.borrow_mut();
            let binding = format!("@declared-random-sound:{}", state.next_random);
            state.next_random += 1;
            let sound_id = state.next_sound;
            state.next_sound -= 1;
            let objects = children.iter().map(|name| {
                state.by_binding.get(name).map(|value| value.sound_id)
                    .or_else(|| state.loaded_names.get(name).copied()).unwrap()
            }).collect::<Vec<_>>();
            let children = SoundChildren { objects: objects.into() };
            let request = Rc::new(ContentSoundRequest {
                binding: binding.clone(),
                sound_id,
                kind: ContentSoundKind::Random(children),
            });
            state.random_by_id.insert(sound_id, request.clone());
            state.by_binding.insert(binding.clone(), request.clone());
            state.requests.push(request);
            return Ok(binding);
        }
        if headless {
            return Ok("none".into());
        }
        let name = super::patch_fields::string(value)?;
        if super::patch_assets::VANILLA_SOUNDS.contains(&name.as_str()) {
            self.reference(&name);
            return Ok(name);
        }
        // Core.assets lookup order precedes FileTree, including DataPatch reads.
        for candidate in [format!("{name}.ogg"), format!("{name}.mp3"), name.clone()] {
            if loaded_names.contains(&candidate) || self.0.borrow().loaded_names.contains_key(&candidate) {
                let mut state = self.0.borrow_mut();
                let sound_id = state.loaded_names[&candidate];
                let binding = format!("@declared-sound-object:{sound_id}");
                if !state.by_binding.contains_key(&binding) {
                    let request = Rc::new(ContentSoundRequest {
                        binding: binding.clone(),
                        sound_id,
                        kind: ContentSoundKind::Named(candidate),
                    });
                    state.by_binding.insert(binding.clone(), request);
                }
                return Ok(binding);
            }
        }
        if !allow_asset_loading {
            warnings.push(format!("Sound not found: {name}"));
            return Ok("none".into());
        }
        let mut state = self.0.borrow_mut();
        if let Some(request) = state.file_names.get(&name) {
            return Ok(request.binding.clone());
        }
        let binding = format!("@declared-file-sound:{}", state.file_names.len());
        let sound_id = state.next_sound;
        state.next_sound -= 1;
        let request = Rc::new(ContentSoundRequest {
            binding: binding.clone(),
            sound_id,
            kind: ContentSoundKind::Named(name.clone()),
        });
        state.file_names.insert(name, request.clone());
        state.by_binding.insert(binding.clone(), request.clone());
        state.requests.push(request);
        Ok(binding)
    }
}
