// Source: core/src/mindustry/audio/SoundLoop.java
use super::SoundId;

pub trait SoundBackend {
    fn calc_volume(&self, sound: SoundId, x: f32, y: f32) -> f32;
    fn calc_pan(&self, sound: SoundId, x: f32, y: f32) -> f32;
    fn calc_falloff(&self, sound: SoundId, x: f32, y: f32) -> f32;
    fn loop_sound(&mut self, sound: SoundId, volume: f32, pitch: f32, pan: f32) -> i32;
    fn stop_voice(&mut self, id: i32);
    fn stop_sound(&mut self, sound: SoundId);
    fn set_voice(&mut self, id: i32, pan: f32, volume: f32);
    fn set_pitch(&mut self, id: i32, pitch: f32);
    fn protect_voice(&mut self, id: i32, protected: bool);
    fn is_voice_playing(&self, id: i32) -> bool;
}

#[derive(Debug, Clone)]
pub struct SoundLoop {
    pub sound: SoundId,
    id: i32,
    volume: f32,
    pub base_volume: f32,
}

impl SoundLoop {
    pub const FADE_SPEED: f32 = 0.05;

    pub fn new(sound: SoundId, base_volume: f32) -> Self {
        Self {
            sound,
            id: -1,
            volume: 0.0,
            base_volume,
        }
    }

    pub fn id(&self) -> i32 {
        self.id
    }
    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn update(
        &mut self,
        audio: &mut (impl SoundBackend + ?Sized),
        x: f32,
        y: f32,
        play: bool,
        volume_scl: f32,
        delta: f32,
    ) {
        if self.base_volume <= 0.0 {
            return;
        }
        if self.id < 0 {
            if play {
                let volume = audio.calc_volume(self.sound, x, y)
                    * self.volume
                    * self.base_volume
                    * volume_scl;
                self.id =
                    audio.loop_sound(self.sound, volume, 1.0, audio.calc_pan(self.sound, x, y));
            }
        } else {
            if play {
                self.volume = (self.volume + Self::FADE_SPEED * delta).clamp(0.0, 1.0);
            } else {
                self.volume = (self.volume - Self::FADE_SPEED * delta).clamp(0.0, 1.0);
                if self.volume <= 0.001 {
                    audio.stop_voice(self.id);
                    self.id = -1;
                    return;
                }
            }
            let volume =
                audio.calc_volume(self.sound, x, y) * self.volume * self.base_volume * volume_scl;
            audio.set_voice(self.id, audio.calc_pan(self.sound, x, y), volume);
        }
    }

    pub fn stop(&mut self, audio: &mut (impl SoundBackend + ?Sized)) {
        if self.id != -1 {
            audio.stop_voice(self.id);
            self.id = -1;
            self.volume = 0.0;
        }
    }
}
