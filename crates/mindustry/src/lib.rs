//! Rust implementations of the corresponding Mindustry source packages.

pub mod ai;
pub mod arc;
pub mod asyncs;
pub mod audio;
pub mod content;
pub mod core;
pub mod ctype;
pub mod editor;
pub mod entities;
pub mod game;
pub mod graphics;
pub mod input;
pub mod io;
pub mod logic;
pub mod maps;
pub mod modding;
pub mod net;
pub mod service;
pub mod type_;
pub mod ui;
pub mod world;

/// Java `short` content identifiers, scoped by content type.
pub type ContentId = i16;

/// Unsigned team identifiers used by the network and save formats.
pub type TeamId = u8;

/// Java `int` identifiers for generated entity instances.
pub type EntityId = i32;

/// Packed tile coordinates: x in the high 16 bits and y in the low 16 bits.
pub type TilePosition = i32;
