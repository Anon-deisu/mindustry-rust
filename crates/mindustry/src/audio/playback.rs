// Source: Arc/arc-core/src/arc/audio/Sound.java
// Source: core/src/mindustry/audio/SoundControl.java
// Source: core/src/mindustry/audio/SoundLoop.java
//! Synchronous scene-thread audio calls. Device ownership stays in the native host.
use crate::arc::math::Rand;
use super::{SoundId, SoundLoop};

#[derive(Clone, Copy)]
pub struct SoundListener {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub sfx_volume_percent: i32,
    pub headless: bool,
}

pub trait MusicPlayback {
    fn control(&mut self) -> &mut super::SoundControl;
    fn logic_music_state(
        &self, data: &crate::modding::data_manager::DataManagerHandle,
    ) -> (bool, Option<Vec<u16>>);
    fn logic_find_music(&mut self, name: &[u16]) -> Option<super::MusicId>;
    fn logic_music(&mut self, random: &mut Rand, music: Option<super::MusicId>,
        interrupt: bool, music_volume_percent: i32, rule_music_volume: f32);
    fn reload_music(&mut self);
    fn reset_music(&mut self, random: &mut Rand, now_ms: i64);
    fn wave_music(&mut self, random: &mut Rand, state: &mut crate::game::GameState,
        planet: &crate::type_::Planet, core_health: Option<f32>,
        music_volume_percent: i32, boss_spawned: bool);
}

pub trait SoundPlayback {
    fn music_control(&mut self) -> Option<&mut dyn MusicPlayback>;
    fn logic_sound(&self, registry_id: i32) -> SoundId;
    fn logic_sfx_volume(&self) -> f32;
    fn logic_at(&mut self, random: &mut Rand, listener: SoundListener, sound: SoundId,
        x: f32, y: f32, pitch: f32, volume: f32, limit: bool);
    fn logic_global(&mut self, random: &mut Rand, sound: SoundId,
        volume: f32, pitch: f32, pan: f32, limit: bool);
    fn sound_id(&self, name: &str) -> SoundId;
    fn at(&mut self, random: &mut Rand, listener: SoundListener,
        name: &str, x: f32, y: f32, pitch: f32, volume: f32);
    fn random_at(&mut self, random: &mut Rand, listener: SoundListener,
        names: &[String], x: f32, y: f32, pitch: f32, volume: f32);
    fn music(&mut self, music: super::MusicId, volume: f32, restart: bool);
    fn global(&mut self, random: &mut Rand, listener: SoundListener,
        name: &str, volume: f32, pitch: f32, pan: f32);
    fn ambient_loop(&mut self, listener: SoundListener,
        name: &str, x: f32, y: f32, volume: f32, pitch: f32);
    fn update_loop(&mut self, random: &mut Rand, listener: SoundListener,
        state: &mut SoundLoop, x: f32, y: f32, playing: bool,
        volume_scale: f32, delta: f32);
    fn stop_loop(&mut self, state: &mut SoundLoop);
}

/// Core.audio exists without a device in the headless backend. Virtual
/// RandomSound dispatch still selects its child before Sound.play returns -1.
pub struct SilentSoundPlayback {
    pub declarations: crate::modding::declared_sounds::DeclaredSounds,
    headless: bool,
}
impl SilentSoundPlayback {
    pub fn new(declarations: &crate::modding::declared_sounds::DeclaredSounds, headless: bool) -> Self {
        Self { declarations: declarations.clone(), headless }
    }
    fn select(&self, random: &mut Rand, id: SoundId) {
        if let Some(request) = self.declarations.random(id) {
            let crate::modding::declared_sounds::ContentSoundKind::Random(children) = &request.kind else { unreachable!() };
            let children = children.ids();
            if !children.is_empty() {
                let child = children[random.random_int_max(children.len() as i32 - 1) as usize];
                self.select(random, child);
            }
        }
    }
    pub fn falloff(&self, listener: SoundListener, x: f32, y: f32) -> f32 {
        if self.headless { return 1.0; }
        let dx = x - listener.x;
        let dy = y - listener.y;
        (1.0 / ((dx * dx + dy * dy) / 16_000.0)).clamp(0.0, 1.0)
    }
    pub fn with_backend<R>(&self, random: &mut Rand, listener: SoundListener,
        action: impl FnOnce(&mut SilentSoundBackend<'_>) -> R) -> R {
        action(&mut SilentSoundBackend { owner: self, random, listener })
    }
}
impl SoundPlayback for SilentSoundPlayback {
    // A headless server has no Control/SoundControl instance.
    fn music_control(&mut self) -> Option<&mut dyn MusicPlayback> { None }
    fn logic_sound(&self, registry_id: i32) -> SoundId {
        self.declarations.sound_from_registry(registry_id)
    }
    fn logic_sfx_volume(&self) -> f32 { 0.0 }
    fn logic_at(&mut self, random: &mut Rand, listener: SoundListener, sound: SoundId,
        x: f32, y: f32, _pitch: f32, volume: f32, _limit: bool) {
        let volume = self.falloff(listener, x, y) * 0.0 * volume;
        if volume < 0.005 { return; }
        self.select(random, sound);
    }
    fn logic_global(&mut self, random: &mut Rand, sound: SoundId,
        _volume: f32, _pitch: f32, _pan: f32, _limit: bool) {
        self.select(random, sound);
    }
    fn sound_id(&self, name: &str) -> SoundId {
        self.declarations.loaded_sound_id(name).unwrap()
    }
    fn at(&mut self, random: &mut Rand, listener: SoundListener,
        name: &str, x: f32, y: f32, _pitch: f32, volume: f32) {
        // Arc Audio.sfxVolume remains zero when initialize did not install
        // its update callback (MockAudio / disableAudio).
        let volume = self.falloff(listener, x, y) * 0.0 * volume;
        if volume < 0.005 { return; }
        self.select(random, self.sound_id(name));
    }
    fn random_at(&mut self, random: &mut Rand, listener: SoundListener,
        names: &[String], x: f32, y: f32, _pitch: f32, volume: f32) {
        // Arc Audio.sfxVolume remains zero when initialize did not install
        // its update callback (MockAudio / disableAudio).
        let volume = self.falloff(listener, x, y) * 0.0 * volume;
        if volume < 0.005 || names.is_empty() { return; }
        let child = random.random_int_max(names.len() as i32 - 1) as usize;
        self.select(random, self.sound_id(&names[child]));
    }
    fn global(&mut self, random: &mut Rand, _listener: SoundListener,
        name: &str, _volume: f32, _pitch: f32, _pan: f32) {
        self.select(random, self.sound_id(name));
    }
    fn music(&mut self, _music: super::MusicId, _volume: f32, _restart: bool) {}
    fn ambient_loop(&mut self, _listener: SoundListener, _name: &str,
        _x: f32, _y: f32, _volume: f32, _pitch: f32) {}
    fn update_loop(&mut self, random: &mut Rand, listener: SoundListener,
        state: &mut SoundLoop, x: f32, y: f32, playing: bool,
        volume_scale: f32, delta: f32) {
        self.with_backend(random, listener, |backend| state.update(backend, x, y, playing, volume_scale, delta));
    }
    fn stop_loop(&mut self, state: &mut SoundLoop) { state.stop_local(); }
}
pub struct SilentSoundBackend<'a> {
    owner: &'a SilentSoundPlayback,
    random: &'a mut Rand,
    listener: SoundListener,
}
impl SilentSoundBackend<'_> {
    pub fn random(&mut self) -> &mut Rand { self.random }
}
impl super::SoundBackend for SilentSoundBackend<'_> {
    fn calc_volume(&self, _sound: SoundId, x: f32, y: f32) -> f32 {
        self.owner.falloff(self.listener, x, y) * 0.0
    }
    fn calc_pan(&self, _sound: SoundId, x: f32, _y: f32) -> f32 {
        if self.owner.headless { 0.0 } else { ((x - self.listener.x) / (self.listener.width / 2.0)).clamp(-0.9, 0.9) }
    }
    fn calc_falloff(&self, _sound: SoundId, x: f32, y: f32) -> f32 { self.owner.falloff(self.listener, x, y) }
    fn loop_sound(&mut self, sound: SoundId, _volume: f32, _pitch: f32, _pan: f32) -> i32 {
        self.owner.select(self.random, sound); -1
    }
    fn stop_voice(&mut self, _id: i32) {}
    fn stop_sound(&mut self, _sound: SoundId) {}
    fn set_voice(&mut self, _id: i32, _pan: f32, _volume: f32) {}
    fn set_pitch(&mut self, _id: i32, _pitch: f32) {}
    fn protect_voice(&mut self, _id: i32, _protected: bool) {}
    fn is_voice_playing(&self, _id: i32) -> bool { false }
    fn voice_stop(&self, _id: i32) -> std::rc::Rc<dyn super::sound_loop::VoiceStop> {
        unreachable!("device-free Sound.play never returns a voice")
    }
}
