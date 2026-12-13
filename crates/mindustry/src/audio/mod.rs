//! Sound and music state machines. Device playback is supplied by the client.
pub mod ambient_source;
pub mod building_ambient;
pub mod building_ambient_control;
pub mod event_runtime;
pub mod music_container;
pub mod sound_control;
pub mod sound_choice;
pub mod sound_loop;
pub mod playback;
pub mod sound_priority;

pub use ambient_source::AmbientSource;
pub use music_container::MusicContainer;
pub use sound_control::{
    AmbientEnvironment, AmbientThread, MusicAssets, MusicBackend, MusicFrame, MusicKind, MusicSelection, SoundControl,
    SoundData,
};
pub use sound_loop::{SoundBackend, SoundLoop};
pub use sound_choice::SoundChoice;

pub type SoundId = i32;
pub type MusicId = i32;
