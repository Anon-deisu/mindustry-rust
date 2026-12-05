// Source: Arc/arc-core/src/arc/audio/Sound.java
// Source: core/src/mindustry/audio/SoundControl.java
//! Short native audio borrows shared by map assets and synchronous game calls.
use crate::audio_backend::NativeAudio;
use mindustry::{
    arc::math::Rand,
    audio::{SoundControl, SoundId, SoundLoop, MusicBackend,
        playback::{SoundListener, SoundPlayback, SilentSoundPlayback}},
    modding::declared_sounds::DeclaredSounds,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub(crate) struct NativeAudioAccess<'a>(Rc<RefCell<&'a mut Option<NativeAudio>>>);
impl<'a> NativeAudioAccess<'a> {
    pub(crate) fn new(audio: &'a mut Option<NativeAudio>) -> Self { Self(Rc::new(RefCell::new(audio))) }
    pub(crate) fn with<R>(&self, run: impl FnOnce(&mut Option<NativeAudio>) -> R) -> R {
        run(&mut **self.0.borrow_mut())
    }
    pub(crate) fn with_ref<R>(&self, run: impl FnOnce(&Option<NativeAudio>) -> R) -> R {
        run(&**self.0.borrow())
    }
}
pub(crate) struct NativeSoundHost<'audio, 'frame> {
    audio: NativeAudioAccess<'audio>,
    control: &'frame mut SoundControl,
    silent: SilentSoundPlayback,
}
impl<'audio, 'frame> NativeSoundHost<'audio, 'frame> {
    pub(crate) fn new(audio: &'audio mut Option<NativeAudio>, control: &'frame mut SoundControl, declarations: &DeclaredSounds) -> Self {
        Self::with_access(NativeAudioAccess::new(audio), control, declarations)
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
    fn music(&mut self, name: &str, volume: f32, restart: bool) {
        self.audio.with(|audio| { if let Some(audio) = audio {
            let music = audio.music_id(name);
            if restart { audio.music_stop(music); }
            audio.music_play(music);
            audio.music_set_volume(music, volume);
        } });
    }
    fn ambient_loop(&mut self, listener: SoundListener, name: &str,
        x: f32, y: f32, volume: f32, pitch: f32) {
        if name == "none" { return; }
        self.audio.with(|audio| { if let Some(audio) = audio {
            Self::listen(audio, listener);
            self.control.add_loop(audio, audio.sound_id(name), x, y, volume, pitch);
        } });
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
