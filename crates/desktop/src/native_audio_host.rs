// Source: Arc/arc-core/src/arc/audio/Sound.java
// Source: core/src/mindustry/audio/SoundControl.java
//! Short native audio borrows shared by map assets and synchronous game calls.
use crate::{audio_backend::NativeAudio, disabled_music::DisabledMusic};
use mindustry::{
    arc::math::Rand,
    audio::{SoundControl, SoundId, SoundLoop, MusicBackend,
        playback::{MusicPlayback, SoundListener, SoundPlayback, SilentSoundPlayback}},
    modding::declared_sounds::DeclaredSounds,
};
use std::{cell::RefCell, rc::Rc};

pub(crate) type DisabledMusicOwner = Option<Rc<RefCell<DisabledMusic>>>;

#[derive(Clone)]
pub(crate) struct NativeAudioAccess<'a> {
    device: Rc<RefCell<&'a mut Option<NativeAudio>>>,
    disabled: DisabledMusicOwner,
}
impl<'a> NativeAudioAccess<'a> {
    pub(crate) fn new(audio: &'a mut Option<NativeAudio>, disabled: &DisabledMusicOwner) -> Self {
        Self { device: Rc::new(RefCell::new(audio)), disabled: disabled.clone() }
    }
    pub(crate) fn with<R>(&self, run: impl FnOnce(&mut Option<NativeAudio>) -> R) -> R {
        run(&mut **self.device.borrow_mut())
    }
    pub(crate) fn with_ref<R>(&self, run: impl FnOnce(&Option<NativeAudio>) -> R) -> R {
        run(&**self.device.borrow())
    }
}
pub(crate) struct NativeSoundHost<'audio, 'frame> {
    audio: NativeAudioAccess<'audio>,
    control: &'frame mut SoundControl,
    silent: SilentSoundPlayback,
}
impl<'audio, 'frame> NativeSoundHost<'audio, 'frame> {
    pub(crate) fn new(audio: &'audio mut Option<NativeAudio>, control: &'frame mut SoundControl,
        declarations: &DeclaredSounds, disabled: &DisabledMusicOwner) -> Self {
        Self::with_access(NativeAudioAccess::new(audio, disabled), control, declarations)
    }
    pub(crate) fn with_access(audio: NativeAudioAccess<'audio>, control: &'frame mut SoundControl, declarations: &DeclaredSounds) -> Self {
        Self { audio, control, silent: SilentSoundPlayback::new(declarations, false) }
    }
    fn listen(audio: &mut NativeAudio, listener: SoundListener) {
        audio.set_camera(listener.x, listener.y, listener.width);
        audio.set_sfx_volume(listener.sfx_volume_percent);
    }
}
impl SoundPlayback for NativeSoundHost<'_, '_> {
    fn music_control(&mut self) -> Option<&mut dyn MusicPlayback> { Some(self) }
    fn logic_sound(&self, registry_id: i32) -> SoundId {
        self.silent.declarations.sound_from_registry(registry_id)
    }
    fn logic_sfx_volume(&self) -> f32 {
        self.audio.with_ref(|audio| audio.as_ref().map_or(0.0, |audio| audio.sfx_volume))
    }
    fn logic_at(&mut self, random: &mut Rand, listener: SoundListener, sound: SoundId,
        x: f32, y: f32, pitch: f32, volume: f32, limit: bool) {
        self.audio.with(|audio| match audio {
            Some(audio) => {
                Self::listen(audio, listener);
                audio.with_random(random, |audio| { audio.play_at_limited(sound, x, y, pitch, volume, limit); });
            }
            None => self.silent.logic_at(random, listener, sound, x, y, pitch, volume, limit),
        });
    }
    fn logic_global(&mut self, random: &mut Rand, sound: SoundId,
        volume: f32, pitch: f32, pan: f32, limit: bool) {
        self.audio.with(|audio| match audio {
            Some(audio) => audio.with_random(random, |audio| {
                audio.play_sound(sound, volume, pitch, pan, false, limit);
            }),
            None => self.silent.logic_global(random, sound, volume, pitch, pan, limit),
        });
    }
    fn sound_id(&self, name: &str) -> SoundId {
        self.audio.with_ref(|audio| match audio {
            Some(audio) => audio.sound_id(name),
            None => self.silent.sound_id(name),
        })
    }
    fn at(&mut self, random: &mut Rand, listener: SoundListener, name: &str,
        x: f32, y: f32, pitch: f32, volume: f32) {
        self.audio.with(|audio| match audio {
            Some(audio) => { Self::listen(audio, listener); audio.with_random(random, |audio| {
                audio.play_at(audio.sound_id(name), x, y, pitch, volume);
            }); }
            None => self.silent.at(random, listener, name, x, y, pitch, volume),
        });
    }
    fn random_at(&mut self, random: &mut Rand, listener: SoundListener,
        names: &[String], x: f32, y: f32, pitch: f32, volume: f32) {
        self.audio.with(|audio| match audio {
            Some(audio) => { Self::listen(audio, listener); audio.play_random_at(random, names, x, y, pitch, volume); }
            None => self.silent.random_at(random, listener, names, x, y, pitch, volume),
        });
    }
    fn global(&mut self, random: &mut Rand, listener: SoundListener, name: &str,
        volume: f32, pitch: f32, pan: f32) {
        self.audio.with(|audio| match audio {
            Some(audio) => { Self::listen(audio, listener); audio.with_random(random, |audio| {
                audio.play_sound(audio.sound_id(name), volume * audio.sfx_volume, pitch, pan, false, true);
            }); }
            None => self.silent.global(random, listener, name, volume, pitch, pan),
        });
    }
    fn music(&mut self, music: mindustry::audio::MusicId, volume: f32, restart: bool) {
        self.audio.with(|audio| match audio {
            Some(audio) => {
                if restart { audio.music_stop(music); }
                audio.music_play(music);
                audio.music_set_volume(music, volume);
            }
            None => self.audio.disabled.as_ref().unwrap().borrow_mut().play_landing(music, volume, restart),
        });
    }
    fn ambient_loop(&mut self, listener: SoundListener, name: &str,
        x: f32, y: f32, volume: f32, pitch: f32) {
        if name == "none" || volume <= 0.00001 { return; }
        self.audio.with(|audio| match audio {
            Some(audio) => {
                Self::listen(audio, listener);
                self.control.add_loop(audio, audio.sound_id(name), x, y, volume, pitch);
            }
            None => self.control.add_loop_falloff(self.silent.sound_id(name), x, y,
                self.silent.falloff(listener, x, y), volume, pitch),
        });
    }
    fn update_loop(&mut self, random: &mut Rand, listener: SoundListener,
        state: &mut SoundLoop, x: f32, y: f32, playing: bool,
        volume_scale: f32, delta: f32) {
        self.audio.with(|audio| match audio {
            Some(audio) => { Self::listen(audio, listener); audio.with_random(random, |audio| {
                state.update(audio, x, y, playing, volume_scale, delta);
            }); }
            None => self.silent.update_loop(random, listener, state, x, y, playing, volume_scale, delta),
        });
    }
    fn stop_loop(&mut self, state: &mut SoundLoop) { state.stop_local(); }
}


impl MusicPlayback for NativeSoundHost<'_, '_> {
    fn control(&mut self) -> &mut SoundControl { self.control }
    fn logic_music_state(
        &self, data: &mindustry::modding::data_manager::DataManagerHandle,
    ) -> (bool, Option<Vec<u16>>) {
        self.audio.with_ref(|audio| match audio {
            Some(audio) => {
                let playing = self.control.is_playing(audio);
                let name = self.control.current()
                    .and_then(|id| audio.logic_music_name(Rc::as_ptr(data) as usize, id));
                (playing, name)
            }
            // DisabledMusic owns empty Music instances without a file or voice.
            None => (false, None),
        })
    }
    fn logic_find_music(&mut self, name: &[u16]) -> Option<mindustry::audio::MusicId> {
        let disabled = self.audio.disabled.clone();
        self.audio.with(|audio| match audio {
            Some(audio) => SoundControl::find_music_utf16(Some(name), audio),
            None => SoundControl::find_music_utf16(Some(name), &mut *disabled.as_ref().unwrap().borrow_mut()),
        })
    }
    fn logic_music(&mut self, random: &mut Rand, music: Option<mindustry::audio::MusicId>,
        interrupt: bool, music_volume_percent: i32, rule_music_volume: f32) {
        let control = &mut *self.control;
        let disabled = self.audio.disabled.clone();
        self.audio.with(|audio| match audio {
            Some(audio) => control.play_music(audio, music, interrupt, music_volume_percent, rule_music_volume),
            None => disabled.as_ref().unwrap().borrow_mut().with_music(random, |audio| {
                control.play_music(audio, music, interrupt, music_volume_percent, rule_music_volume);
            }),
        });
    }

    fn reload_music(&mut self) {
        let control = &mut *self.control;
        let disabled = self.audio.disabled.clone();
        self.audio.with(|audio| match audio {
            Some(audio) => {
                control.reload(|name| audio.music_id(name));
                audio.assign_loaded_ui_bus();
            }
            None => {
                let music = disabled.as_ref().unwrap().borrow();
                control.reload(|name| music.music_id(name));
            }
        });
    }

    fn reset_music(&mut self, random: &mut Rand, now_ms: i64) {
        let control = &mut *self.control;
        let disabled = self.audio.disabled.clone();
        self.audio.with(|audio| match audio {
            Some(audio) => {
                control.reset(audio, now_ms);
            }
            None => disabled.as_ref().unwrap().borrow_mut().with_music(
                random, |audio| control.reset(audio, now_ms),
            ),
        });
    }

    fn wave_music(&mut self, random: &mut Rand, state: &mut mindustry::game::GameState,
        planet: &mindustry::type_::Planet, core_health: Option<f32>,
        music_volume_percent: i32, boss_spawned: bool) {
        let control = &mut *self.control;
        let disabled = self.audio.disabled.clone();
        self.audio.with(|audio| match audio {
            Some(audio) => audio.with_random(random, |audio| {
                crate::native_music::wave_music(control, audio, state, planet,
                    core_health, music_volume_percent, boss_spawned);
            }),
            None => disabled.as_ref().unwrap().borrow_mut().with_music(
                random, |audio| {
                    crate::native_music::wave_music(control, audio, state, planet,
                        core_health, music_volume_percent, boss_spawned);
                },
            ),
        });
    }
}

impl super::Application {
    pub(super) fn play_configure_sound(&mut self, name: &str, x: f32, y: f32) {
        self.sync_audio_listener();
        if let Some(audio) = &mut self.audio {
            audio.with_random(&mut self.logic.world.rng, |audio| {
                audio.play_ui_at(name, x, y);
            });
        }
    }
}
