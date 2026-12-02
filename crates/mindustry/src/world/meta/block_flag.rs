// Source: core/src/mindustry/world/meta/BlockFlag.java
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BlockFlag {
    Core,
    Storage,
    Generator,
    Turret,
    Factory,
    Repair,
    Battery,
    Reactor,
    Extinguisher,
    Drill,
    Shield,
    LaunchPad,
    UnitCargoUnloadPoint,
    UnitAssembler,
    HasFogRadius,
    SteamVent,
    BlockRepair,
    Synced,
}
impl BlockFlag {
    pub const ALL: [Self; 18] = [
        Self::Core,
        Self::Storage,
        Self::Generator,
        Self::Turret,
        Self::Factory,
        Self::Repair,
        Self::Battery,
        Self::Reactor,
        Self::Extinguisher,
        Self::Drill,
        Self::Shield,
        Self::LaunchPad,
        Self::UnitCargoUnloadPoint,
        Self::UnitAssembler,
        Self::HasFogRadius,
        Self::SteamVent,
        Self::BlockRepair,
        Self::Synced,
    ];
    pub const ALL_LOGIC: [Self; 10] = [
        Self::Core,
        Self::Storage,
        Self::Generator,
        Self::Turret,
        Self::Factory,
        Self::Repair,
        Self::Battery,
        Self::Reactor,
        Self::Drill,
        Self::Shield,
    ];
}
