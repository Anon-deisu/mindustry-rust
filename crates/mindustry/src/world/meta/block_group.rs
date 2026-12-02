// Source: core/src/mindustry/world/meta/BlockGroup.java
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BlockGroup {
    #[default]
    None,
    Walls,
    Projectors,
    Turrets,
    Transportation,
    Power,
    Liquids,
    Drills,
    Units,
    Logic,
    Payloads,
    Heat,
}
impl BlockGroup {
    pub fn any_replace(self) -> bool {
        matches!(
            self,
            Self::Walls
                | Self::Projectors
                | Self::Turrets
                | Self::Transportation
                | Self::Liquids
                | Self::Logic
                | Self::Payloads
                | Self::Heat
        )
    }
}
