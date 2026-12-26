// Source: core/src/mindustry/world/meta/BuildVisibility.java
#[derive(Clone, Debug)]
pub struct VisibilityContext {
    pub editor: bool,
    pub game: bool,
    pub campaign: bool,
    pub core_zone_present: bool,
    pub allow_edit_world_processors: bool,
    pub infinite_resources: bool,
    pub legacy_launch_pads: bool,
    pub lighting: bool,
    pub fog: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub enum BuildVisibility {
    #[default]
    Hidden,
    Shown,
    DebugOnly,
    EditorOnly,
    CoreZoneOnly,
    WorldProcessorOnly,
    SandboxOnly,
    CampaignOnly,
    LegacyLaunchPadOnly,
    NotLegacyLaunchPadOnly,
    LightingOnly,
    FogOnly,
    Custom(fn(Option<&VisibilityContext>, bool) -> bool),
}
impl BuildVisibility {
    pub fn visible(
        self,
        state: Option<&VisibilityContext>,
        advanced_launch_pad_unlocked: bool,
    ) -> bool {
        match self {
            Self::Hidden | Self::DebugOnly => false,
            Self::Shown => true,
            Self::EditorOnly => state.unwrap().editor,
            Self::CoreZoneOnly => {
                let s = state.unwrap();
                s.core_zone_present || !s.game
            }
            Self::WorldProcessorOnly => {
                let s = state.unwrap();
                s.editor || s.allow_edit_world_processors
            }
            Self::SandboxOnly => state.is_none_or(|s| s.infinite_resources),
            Self::CampaignOnly => state.is_none_or(|s| s.campaign || !s.game),
            Self::LegacyLaunchPadOnly => {
                state.is_none_or(|s| s.campaign && s.legacy_launch_pads)
                    && advanced_launch_pad_unlocked
            }
            Self::NotLegacyLaunchPadOnly => state.is_none_or(|s| {
                !s.game || s.infinite_resources || s.campaign && !s.legacy_launch_pads
            }),
            Self::LightingOnly => {
                state.is_none_or(|s| s.lighting || s.campaign || !s.game || s.infinite_resources)
            }
            Self::FogOnly => state.is_none_or(|s| s.fog || s.editor || !s.game),
            Self::Custom(visible) => visible(state, advanced_launch_pad_unlocked),
        }
    }
}
