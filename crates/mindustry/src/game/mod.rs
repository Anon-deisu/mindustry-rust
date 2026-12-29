pub mod attack_indicators;
pub mod building_events;
pub mod campaign_rules;
pub mod campaign_stats;
pub mod difficulty;
pub mod event_type;
pub mod fog_control;
pub mod game_state;
pub mod game_stats;
pub mod gamemode;
pub(crate) mod json_fields;
pub mod map_markers;
pub mod map_objectives;
mod map_objectives_json;
pub mod objective_markers;
pub mod objective_runtime;
pub mod objective_text;
pub mod objectives;
pub mod rules;
mod rules_json;
pub mod saves;
pub mod schematic;
pub mod schematics;
mod schematics_generation;
pub mod schematics_library;
mod schematics_selection;
pub mod sector_info;
pub mod spawn_group;
mod stats_json;
pub mod team;
pub mod team_cleanup;
pub mod team_unit_count;
pub mod teams;
pub mod universe;
pub mod waves;

pub use attack_indicators::{AttackIndicators, Indicator};
pub use campaign_rules::CampaignRules;
pub use campaign_stats::CampaignStats;
pub use difficulty::Difficulty;
pub use fog_control::{FogBits, FogControl, FogData, FogEvent};
pub use game_state::{GameState, State, StateChangeEvent};
pub use game_stats::GameStats;
pub use gamemode::Gamemode;
pub use map_markers::{MapMarkers, MarkerChannel};
pub use map_objectives::{
    MapObjective, MapObjectiveContext, MapObjectiveKind, MapObjectiveUpdateContext, MapObjectives,
    ObjectiveMembership, ObjectiveRef, collect_map_objectives,
};
pub use objective_markers::{MarkerKind, ObjectiveMarker};
pub use objective_runtime::{ObjectiveRuntimeEvent, update_map_objectives};
pub use objectives::{Objective, ObjectiveContext};
pub use rules::{Rules, TeamRule, TeamRules};
pub use saves::{
    SaveBackend, SaveExportRequest, SaveFrame, SaveLoadReport, SaveLoadRequest, SavePreviewBackend,
    SaveSlot, SaveWriteRequest, Saves,
};
pub use schematic::{Schematic, Stile};
pub use schematics::{SchematicBlockKind, Schematics};
pub use schematics_library::{SchematicLibraryContext, SchematicLoadReport, SchematicsLibrary};
pub use sector_info::{ExportStat, SectorInfo};
pub use spawn_group::SpawnGroup;
pub use team::Team;
pub use team_unit_count::{TeamUnitCount, TeamUnitCountRef, TeamUnitCounts};
pub use teams::{
    BlockPlan, BlockPlanRef, TeamBuildingIndex, TeamBuildingIndexRef, TeamBuildingIndices,
    TeamData, Teams,
};
pub use universe::{SchematicHandle, Universe, UniverseEvent};
pub use waves::Waves;
