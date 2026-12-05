pub mod block;
mod block_research;
pub mod building;
pub mod building_ref;
pub(crate) mod retained_objects;
pub(crate) mod retained_logic;
pub use building_ref::BuildingRef;
pub mod building_configuration;
pub mod command_building;
pub use building_configuration::BuildingConfigurationContext;
pub mod build;
pub mod build_context;
pub use build_context::{BuildingCreateContext, ItemContext};
pub mod consumers;
pub mod edges;
pub mod meta;
pub mod modules;
pub mod tile;
pub mod tiles;
pub mod tile_gen;
pub use tile_gen::TileGen;
pub mod blocks;
pub mod directional_item_buffer;
pub mod item_buffer;

pub use block::{Block, BlockKind};
pub use building::Building;
pub use tile::{Tile, TileKind, TileRef};
pub use tiles::Tiles;
pub use directional_item_buffer::DirectionalItemBuffer;
pub use item_buffer::ItemBuffer;

pub const TILE_SIZE: f32 = 8.0;

pub mod draw;
pub mod world_params;
pub mod color_mapper;
pub use world_params::WorldParams;
