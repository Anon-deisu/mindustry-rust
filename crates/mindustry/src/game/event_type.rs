// Source: core/src/mindustry/game/EventType.java
pub use super::game_state::StateChangeEvent;
use crate::{
    ContentId, TeamId,
    ctype::ContentValue,
    entities::entity_pool::EntityHandle,
    io::type_io::Object,
    type_::{ItemStack, SectorId},
    world::building_ref::BuildingRef,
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
    player: EntityHandle,
    menu_id: i32,
    option: i32
});
event!(MenuBuilderOptionChooseEvent {
    player: EntityHandle,
    menu_id: i32,
    result: std::rc::Rc<std::cell::RefCell<crate::ui::menu_builder::MenuResult>>
});
event!(TextInputEvent { player: EntityHandle, text_input_id: i32, text: Option<String> });
event!(PlayerChatEvent {
    player: EntityHandle,
    message: String
});
event!(ClientChatEvent { message: String });
event!(SectorCaptureEvent {
    sector: SectorId,
    initial_capture: bool
});
event!(WithdrawEvent {
    tile: BuildingRef,
    player: EntityHandle,
    item: ContentId,
    amount: i32
});
event!(DepositEvent {
    tile: BuildingRef,
    player: EntityHandle,
    item: ContentId,
    amount: i32
});
event!(ConfigEvent { tile: BuildingRef, player: Option<EntityHandle>, value: Object });
event!(TapEvent {
    player: Option<EntityHandle>,
    tile: crate::world::TileRef
});
event!(PickupEvent { carrier: crate::entities::unit_ref::UnitRef, unit: Option<crate::entities::unit_ref::UnitRef>, build: Option<BuildingRef> });
event!(PayloadDropEvent { carrier: crate::entities::unit_ref::UnitRef, unit: Option<crate::entities::unit_ref::UnitRef>, build: Option<BuildingRef> });
event!(UnitControlEvent { player: EntityHandle, unit: Option<crate::entities::unit_ref::UnitRef> });
event!(BuildingCommandEvent {
    player: EntityHandle,
    building: BuildingRef,
    position: crate::world::command_building::CommandPositionRef
});
event!(GameOverEvent { winner: TeamId });
event!(CoreChangeEvent { core: BuildingRef });
event!(UnlockEvent {
    content: ContentValue
});
event!(ResearchEvent {
    content: ContentValue
});
event!(BlockBuildBeginEvent { tile: crate::world::TileRef, team: TeamId, unit: Option<crate::entities::unit_ref::UnitRef>, breaking: bool });
event!(BlockBuildEndEvent { tile: crate::world::TileRef, team: TeamId, unit: Option<crate::entities::unit_ref::UnitRef>, breaking: bool, config: Object });
event!(BuildRotateEvent {
    build: BuildingRef,
    unit: Option<crate::entities::unit_ref::UnitRef>,
    previous: i32
});
event!(BuildSelectEvent {
    tile: crate::world::TileRef,
    team: TeamId,
    builder: crate::entities::unit_ref::UnitRef,
    breaking: bool
});
event!(BlockDestroyEvent {
    tile: super::building_events::SourceTileRef
});
event!(GeneratorPressureExplodeEvent { build: BuildingRef });
event!(BuildingBulletDestroyEvent {
    build: BuildingRef,
    bullet: EntityHandle
});
event!(UnitDestroyEvent {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitBulletDestroyEvent {
    unit: crate::entities::unit_ref::UnitRef,
    bullet: EntityHandle
});
event!(UnitDrownEvent {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitCreateEvent { unit: crate::entities::unit_ref::UnitRef, spawner: Option<BuildingRef>, spawner_unit: Option<crate::entities::unit_ref::UnitRef> });
event!(UnitSpawnEvent {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitUnloadEvent {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitChangeEvent {
    player: EntityHandle,
    unit: Option<crate::entities::unit_ref::UnitRef>
});
event!(ConnectionEvent {
    connection: crate::net::net_connection::NetConnectionRef
});
event!(ConnectPacketEvent {
    connection: crate::net::net_connection::NetConnectionRef,
    packet: crate::net::packets::ConnectPacketRef
});
event!(PlayerConnectionConfirmed { player: EntityHandle });
event!(PlayerJoin { player: EntityHandle });
event!(PlayerConnect { player: EntityHandle });
event!(PlayerLeave { player: EntityHandle });
event!(PlayerBanEvent { player: Option<EntityHandle>, uuid: String });
event!(PlayerUnbanEvent { player: Option<EntityHandle>, uuid: String });
event!(PlayerIpBanEvent { ip: String });
event!(PlayerIpUnbanEvent { ip: String });
event!(AdminRequestEvent { player: EntityHandle, other: Option<EntityHandle>, action: crate::net::packets::AdminAction });

macro_rules! reusable_event {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Default)]
        pub struct $name { $(pub $field: Option<$ty>,)* }
        impl $name { pub fn set(&mut self, $($field: $ty),*) -> &mut Self { $(self.$field = Some($field);)* self } }
    }
}
reusable_event!(BuildDamageEvent {
    build: BuildingRef,
    source: EntityHandle
});
#[derive(Clone, Debug, Default)]
pub struct BulletCreateEvent {
    pub bullet: Option<EntityHandle>,
}
impl BulletCreateEvent {
    pub fn set(&mut self, bullet: Option<EntityHandle>) -> &mut Self {
        self.bullet = bullet;
        self
    }
}
reusable_event!(TilePreChangeEvent {
    tile: crate::world::TileRef
});
reusable_event!(TileChangeEvent {
    tile: crate::world::TileRef
});
reusable_event!(TileFloorChangeEvent {
    tile: crate::world::TileRef,
    previous: crate::ctype::ContentRef,
    floor: crate::ctype::ContentRef
});
reusable_event!(TileOverlayChangeEvent {
    tile: crate::world::TileRef,
    previous: crate::ctype::ContentRef,
    overlay: crate::ctype::ContentRef
});
reusable_event!(BuildTeamChangeEvent {
    previous: TeamId,
    build: BuildingRef
});
reusable_event!(UnitDamageEvent {
    unit: crate::entities::unit_ref::UnitRef,
    bullet: EntityHandle
});

pub struct AtlasPackEvent<'a> {
    pub multi_packer: &'a mut dyn crate::graphics::multi_packer::AtlasPacker,
}
pub struct RulesLoadEvent<'a> {
    pub rules: &'a mut super::Rules,
    pub from_save: bool,
}
pub struct SchematicCreateEvent {
    pub schematic: super::SchematicHandle,
}
pub struct SectorLaunchLoadoutEvent {
    pub sector: SectorId,
    pub from: SectorId,
    pub loadout: super::SchematicHandle,
}
pub struct ClientPreConnectEvent {
    /// Host metadata is owned by the event so it can cross the synchronous
    /// event bus before the native connection is started.
    pub host: crate::net::Host,
}
pub struct DataPatchLoadEvent<'a> {
    pub assets: &'a mut Vec<crate::modding::data::Asset>,
}
