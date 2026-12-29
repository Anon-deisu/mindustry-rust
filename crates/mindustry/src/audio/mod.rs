//! Sound and music state machines. Device playback is supplied by the client.
pub mod ambient_source;
pub mod client_audio;
pub mod music_container;
pub mod sound_control;
pub mod sound_loop;
pub mod sound_priority;

pub use ambient_source::{AmbientRegistrations, AmbientSource};
pub use client_audio::{
    AudioBus, AudioDevice, AudioLoad, AudioRoutes, AudioSettings, AudioSource, ClientAudio,
    PlaybackSource, SoundParameter, SourceParameter,
};
pub use music_container::MusicContainer;
pub use sound_control::{
    AmbientEnvironment, AmbientThread, MusicAssets, MusicBackend, MusicFrame, MusicPlaylist,
    MusicSelection, SoundControl, SoundData,
};
pub use sound_loop::{SoundBackend, SoundLoop};

pub type SoundId = i32;
pub type MusicId = i32;
