// Source: Arc/arc-core/src/arc/graphics/g2d/Animation.java
//! Time-based key-frame playback used by animated content and UI assets.

use crate::arc::math::Rand;
use std::cell::RefCell;

thread_local! {
    static RANDOM: RefCell<Rand> = RefCell::new(Rand::default());
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayMode {
    Normal,
    Reversed,
    Loop,
    LoopReversed,
    LoopPingPong,
    LoopRandom,
}

#[derive(Clone, Debug)]
pub struct Animation<T> {
    key_frames: Vec<T>,
    frame_duration: f32,
    animation_duration: f32,
    last_frame_number: i32,
    last_state_time: f32,
    play_mode: PlayMode,
}

impl<T> Animation<T> {
    pub fn new(frame_duration: f32, key_frames: Vec<T>) -> Self {
        Self {
            animation_duration: key_frames.len() as f32 * frame_duration,
            key_frames,
            frame_duration,
            last_frame_number: 0,
            last_state_time: 0.0,
            play_mode: PlayMode::Normal,
        }
    }

    pub fn key_frames(&self) -> &[T] {
        &self.key_frames
    }
    pub fn key_frames_mut(&mut self) -> &mut [T] {
        &mut self.key_frames
    }
    pub fn frame_duration(&self) -> f32 {
        self.frame_duration
    }
    pub fn animation_duration(&self) -> f32 {
        self.animation_duration
    }
    pub fn play_mode(&self) -> PlayMode {
        self.play_mode
    }
    pub fn set_play_mode(&mut self, play_mode: PlayMode) {
        self.play_mode = play_mode;
    }
    pub fn set_frame_duration(&mut self, frame_duration: f32) {
        self.frame_duration = frame_duration;
        self.animation_duration = self.key_frames.len() as f32 * frame_duration;
    }

    pub fn frame_number(state_time: f32, frame_duration: f32) -> i32 {
        (state_time / frame_duration) as i32
    }

    pub fn key_frame_index(&mut self, state_time: f32) -> usize {
        self.key_frame_index_with_rand(state_time, None)
    }

    pub fn key_frame_index_with_rand(&mut self, state_time: f32, rand: Option<&mut Rand>) -> usize {
        let count = self.key_frames.len() as i32;
        if count == 1 {
            return 0;
        }
        let raw = Self::frame_number(state_time, self.frame_duration);
        let frame = match self.play_mode {
            PlayMode::Normal => raw.min(count - 1),
            PlayMode::Loop => raw % count,
            PlayMode::LoopPingPong => {
                let span = count * 2 - 2;
                let index = raw % span;
                if index >= count { span - index } else { index }
            }
            PlayMode::Reversed => (count - 1).wrapping_sub(raw).max(0),
            PlayMode::LoopReversed => count - (raw % count) - 1,
            PlayMode::LoopRandom => {
                if Self::frame_number(self.last_state_time, self.frame_duration) == raw {
                    self.last_frame_number
                } else {
                    match rand {
                        Some(rng) => rng.next_int_bound(count),
                        None => RANDOM.with_borrow_mut(|rng| rng.next_int_bound(count)),
                    }
                }
            }
        };
        self.last_frame_number = frame;
        self.last_state_time = state_time;
        frame as usize
    }

    pub fn key_frame(&mut self, state_time: f32) -> &T {
        let index = self.key_frame_index(state_time);
        &self.key_frames[index]
    }

    pub fn key_frame_with_looping(&mut self, state_time: f32, looping: bool) -> &T {
        let saved = self.play_mode;
        if looping && matches!(saved, PlayMode::Normal | PlayMode::Reversed) {
            self.play_mode = if saved == PlayMode::Normal {
                PlayMode::Loop
            } else {
                PlayMode::LoopReversed
            };
        } else if !looping && !matches!(saved, PlayMode::Normal | PlayMode::Reversed) {
            self.play_mode = if saved == PlayMode::LoopReversed {
                PlayMode::Reversed
            } else {
                PlayMode::Loop
            };
        }
        let index = self.key_frame_index(state_time);
        self.play_mode = saved;
        &self.key_frames[index]
    }

    pub fn is_animation_finished(&self, state_time: f32) -> bool {
        self.key_frames.len() as i32 - 1 < Self::frame_number(state_time, self.frame_duration)
    }
}
