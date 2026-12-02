// Source: core/src/mindustry/game/EventType.java
pub use super::game_state::StateChangeEvent;
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::Vec2,
    ctype::ContentKey,
    io::type_io::Object,
    type_::{ItemStack, SectorId},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Trigger {
    Shock,
    CannotUpgrade,
    FireCreate,
    OpenConsole,
    BlastFreeze,
    ImpactPower,
    BlastGenerator,
    ShockwaveTowerUse,
    ForceProjectorBreak,
    ThoriumReactorOverheat,
    NeoplasmReact,
    FireExtinguish,
    AcceleratorUse,
    NewGame,
    TutorialComplete,
    FlameAmmo,
    ResupplyTurret,
    TurretCool,
    EnablePixelation,
    ExclusionDeath,
    SuicideBomb,
    OpenWiki,
    TeamCoreDamage,
    SocketConfigChanged,
    Update,
    BeforeGameUpdate,
    AfterGameUpdate,
    UnitCommandChange,
    UnitCommandPosition,
    UnitCommandAttack,
    UnitCommandBoost,
    ImportMod,
    Draw,
    DrawOver,
    PreDraw,
    PostDraw,
    UiDrawBegin,
    UiDrawEnd,
    UniverseDrawBegin,
    UniverseDraw,
    UniverseDrawEnd,
}
impl Trigger {
    pub const ALL: [Self; 41] = [
        Self::Shock,
        Self::CannotUpgrade,
        Self::FireCreate,
        Self::OpenConsole,
        Self::BlastFreeze,
        Self::ImpactPower,
        Self::BlastGenerator,
        Self::ShockwaveTowerUse,
        Self::ForceProjectorBreak,
        Self::ThoriumReactorOverheat,
        Self::NeoplasmReact,
        Self::FireExtinguish,
        Self::AcceleratorUse,
        Self::NewGame,
        Self::TutorialComplete,
        Self::FlameAmmo,
        Self::ResupplyTurret,
        Self::TurretCool,
        Self::EnablePixelation,
        Self::ExclusionDeath,
        Self::SuicideBomb,
        Self::OpenWiki,
        Self::TeamCoreDamage,
        Self::SocketConfigChanged,
        Self::Update,
        Self::BeforeGameUpdate,
        Self::AfterGameUpdate,
        Self::UnitCommandChange,
        Self::UnitCommandPosition,
        Self::UnitCommandAttack,
        Self::UnitCommandBoost,
        Self::ImportMod,
        Self::Draw,
        Self::DrawOver,
        Self::PreDraw,
        Self::PostDraw,
        Self::UiDrawBegin,
        Self::UiDrawEnd,
        Self::UniverseDrawBegin,
        Self::UniverseDraw,
        Self::UniverseDrawEnd,
    ];
    pub fn name(self) -> &'static str {
        [
            "shock",
            "cannotUpgrade",
            "fireCreate",
            "openConsole",
            "blastFreeze",
            "impactPower",
            "blastGenerator",
            "shockwaveTowerUse",
            "forceProjectorBreak",
            "thoriumReactorOverheat",
            "neoplasmReact",
            "fireExtinguish",
            "acceleratorUse",
            "newGame",
            "tutorialComplete",
            "flameAmmo",
            "resupplyTurret",
            "turretCool",
            "enablePixelation",
            "exclusionDeath",
            "suicideBomb",
            "openWiki",
            "teamCoreDamage",
            "socketConfigChanged",
            "update",
            "beforeGameUpdate",
            "afterGameUpdate",
            "unitCommandChange",
            "unitCommandPosition",
            "unitCommandAttack",
            "unitCommandBoost",
            "importMod",
            "draw",
            "drawOver",
            "preDraw",
            "postDraw",
            "uiDrawBegin",
            "uiDrawEnd",
            "universeDrawBegin",
            "universeDraw",
            "universeDrawEnd",
        ][self as usize]
    }
}

macro_rules! empty_events { ($($name:ident),* $(,)?) => { $(
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct $name;
)* }; }
empty_events! {
    WinEvent, LoseEvent, ResizeEvent, MapMakeEvent, MapPublishEvent, SaveWriteEvent, ClientCreateEvent, ServerLoadEvent, DisposeEvent, PlayEvent, ResetEvent, HostEvent, WaveEvent, TurnEvent, LineConfirmEvent, BlockInfoEvent, ContentInitEvent, ModContentLoadEvent, ClientLoadEvent, MusicRegisterEvent, FileTreeInitEvent, WorldLoadEvent, WorldLoadBeginEvent, WorldLoadEndEvent
}

macro_rules! event {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug)]
        pub struct $name { $(pub $field: $ty,)* }
        impl $name { pub fn new($($field: $ty),*) -> Self { Self { $($field,)* } } }
    }
}
event!(TextureStreamEvent { name: String });
event!(SaveLoadEvent { is_map: bool });
event!(SectorLoseEvent { sector: SectorId });
event!(SectorInvasionEvent { sector: SectorId });
event!(LaunchItemEvent { stack: ItemStack });
event!(SectorLaunchEvent { sector: SectorId });
event!(ClientServerConnectEvent {
    ip: String,
    port: i32
});
event!(MenuOptionChooseEvent {
    player: EntityId,
    menu_id: i32,
    option: i32
});
event!(TextInputEvent { player: EntityId, text_input_id: i32, text: Option<String> });
event!(PlayerChatEvent {
    player: EntityId,
    message: String
});
event!(ClientChatEvent { message: String });
event!(SectorCaptureEvent {
    sector: SectorId,
    initial_capture: bool
});
event!(WithdrawEvent {
    tile: EntityId,
    player: EntityId,
    item: ContentId,
    amount: i32
});
event!(DepositEvent {
    tile: EntityId,
    player: EntityId,
    item: ContentId,
    amount: i32
});
event!(ConfigEvent { tile: EntityId, player: Option<EntityId>, value: Object });
event!(TapEvent {
    player: EntityId,
    tile: TilePosition
});
event!(PickupEvent { carrier: EntityId, unit: Option<EntityId>, build: Option<EntityId> });
event!(PayloadDropEvent { carrier: EntityId, unit: Option<EntityId>, build: Option<EntityId> });
event!(UnitControlEvent { player: EntityId, unit: Option<EntityId> });
event!(BuildingCommandEvent {
    player: EntityId,
    building: EntityId,
    position: Vec2
});
event!(GameOverEvent { winner: TeamId });
event!(CoreChangeEvent { core: EntityId });
event!(UnlockEvent {
    content: ContentKey
});
event!(ResearchEvent {
    content: ContentKey
});
event!(BlockBuildBeginEvent { tile: TilePosition, team: TeamId, unit: Option<EntityId>, breaking: bool });
event!(BlockBuildEndEvent { tile: TilePosition, team: TeamId, unit: Option<EntityId>, breaking: bool, config: Object });
event!(BuildRotateEvent { build: EntityId, unit: Option<EntityId>, previous: i32 });
event!(BuildSelectEvent {
    tile: TilePosition,
    team: TeamId,
    builder: EntityId,
    breaking: bool
});
event!(BlockDestroyEvent { tile: TilePosition });
event!(GeneratorPressureExplodeEvent { build: EntityId });
event!(BuildingBulletDestroyEvent {
    build: EntityId,
    bullet: EntityId
});
event!(UnitDestroyEvent { unit: EntityId });
event!(UnitBulletDestroyEvent {
    unit: EntityId,
    bullet: EntityId
});
event!(UnitDrownEvent { unit: EntityId });
event!(UnitCreateEvent { unit: EntityId, spawner: Option<EntityId>, spawner_unit: Option<EntityId> });
event!(UnitSpawnEvent { unit: EntityId });
event!(UnitUnloadEvent { unit: EntityId });
event!(UnitChangeEvent {
    player: EntityId,
    unit: EntityId
});
event!(PlayerConnectionConfirmed { player: EntityId });
event!(PlayerJoin { player: EntityId });
event!(PlayerConnect { player: EntityId });
event!(PlayerLeave { player: EntityId });
event!(PlayerBanEvent { player: Option<EntityId>, uuid: String });
event!(PlayerUnbanEvent { player: Option<EntityId>, uuid: String });
event!(PlayerIpBanEvent { ip: String });
event!(PlayerIpUnbanEvent { ip: String });
event!(AdminRequestEvent { player: EntityId, other: Option<EntityId>, action: crate::net::packets::AdminAction });

macro_rules! reusable_event {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Default)]
        pub struct $name { $(pub $field: Option<$ty>,)* }
        impl $name { pub fn set(&mut self, $($field: $ty),*) -> &mut Self { $(self.$field = Some($field);)* self } }
    }
}
reusable_event!(BuildDamageEvent {
    build: EntityId,
    source: EntityId
});
reusable_event!(BulletCreateEvent { bullet: EntityId });
reusable_event!(TilePreChangeEvent { tile: TilePosition });
reusable_event!(TileChangeEvent { tile: TilePosition });
reusable_event!(TileFloorChangeEvent {
    tile: TilePosition,
    previous: ContentId,
    floor: ContentId
});
reusable_event!(TileOverlayChangeEvent {
    tile: TilePosition,
    previous: ContentId,
    overlay: ContentId
});
reusable_event!(BuildTeamChangeEvent {
    previous: TeamId,
    build: EntityId
});
reusable_event!(UnitDamageEvent {
    unit: EntityId,
    bullet: EntityId
});

pub struct RulesLoadEvent<'a> {
    pub rules: &'a mut super::Rules,
    pub from_save: bool,
}
pub struct SchematicCreateEvent<'a> {
    pub schematic: &'a mut super::Schematic,
}
pub struct SectorLaunchLoadoutEvent<'a> {
    pub sector: SectorId,
    pub from: SectorId,
    pub loadout: &'a mut super::Schematic,
}
pub struct ClientPreConnectEvent<'a> {
    pub host: &'a crate::net::Host,
}
pub struct DataPatchLoadEvent<'a> {
    pub assets: &'a mut Vec<crate::modding::data::Asset>,
}
