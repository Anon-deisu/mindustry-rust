// Source: core/src/mindustry/game/EventType.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::Vec2,
    ctype::{ContentKey, ContentValue},
    entities::entity_pool::EntityHandle,
    io::type_io::Object,
    type_::{ItemStackRef, SectorRef},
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

// Every class event is an allocated object, even when it has no fields.
// Cloning a handle retains that object; constructors allocate a fresh body.
macro_rules! empty_events { ($($name:ident),* $(,)?) => { $(
    #[derive(Clone, Debug)]
    pub struct $name { identity: std::rc::Rc<()> }
    impl $name {
        pub fn new() -> Self { Self { identity: std::rc::Rc::new(()) } }
        pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.identity) as usize }
    }
    impl Default for $name { fn default() -> Self { Self::new() } }
    impl PartialEq for $name { fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.identity, &other.identity) } }
    impl Eq for $name {}
)* }; }
empty_events! {
    WinEvent, LoseEvent, ResizeEvent, MapMakeEvent, MapPublishEvent, SaveWriteEvent, ClientCreateEvent, ServerLoadEvent, DisposeEvent, PlayEvent, ResetEvent, HostEvent, WaveEvent, TurnEvent, LineConfirmEvent, BlockInfoEvent, ContentInitEvent, ModContentLoadEvent, ClientLoadEvent, MusicRegisterEvent, FileTreeInitEvent, WorldLoadEvent, WorldLoadBeginEvent, WorldLoadEndEvent
}

// Fields are borrowed only for a read/write, never across Events.fire or a
// listener callback. Reentrant listeners therefore observe the same live body.
macro_rules! event {
    ($name:ident, $fields:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Debug)]
        pub struct $fields { $(pub $field: $ty,)* }
        #[derive(Clone, Debug)]
        pub struct $name { data: std::rc::Rc<std::cell::RefCell<$fields>> }
        impl $name {
            pub fn new($($field: $ty),*) -> Self {
                Self { data: std::rc::Rc::new(std::cell::RefCell::new($fields { $($field,)* })) }
            }
            pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.data) as usize }
            pub fn fields(&self) -> std::cell::Ref<'_, $fields> { self.data.borrow() }
            pub fn fields_mut(&self) -> std::cell::RefMut<'_, $fields> { self.data.borrow_mut() }
            $(pub fn $field(&self) -> $ty { self.data.borrow().$field.clone() })*
        }
        impl PartialEq for $name { fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.data, &other.data) } }
        impl Eq for $name {}
    }
}
event!(StateChangeEvent, StateChangeEventFields { from: super::game_state::State, to: super::game_state::State });
event!(TextureStreamEvent, TextureStreamEventFields { name: String });
event!(AtlasPackEvent, AtlasPackEventFields {
    multi_packer: crate::graphics::multi_packer::MultiPackerRef
});
event!(SaveLoadEvent, SaveLoadEventFields { is_map: bool });
event!(SectorLoseEvent, SectorLoseEventFields { sector: SectorRef });
event!(SectorInvasionEvent, SectorInvasionEventFields { sector: SectorRef });
event!(LaunchItemEvent, LaunchItemEventFields { stack: ItemStackRef });
event!(SectorLaunchEvent, SectorLaunchEventFields { sector: SectorRef });
event!(ClientServerConnectEvent, ClientServerConnectEventFields {
    ip: String,
    port: i32
});
event!(MenuOptionChooseEvent, MenuOptionChooseEventFields {
    player: EntityHandle,
    menu_id: i32,
    option: i32
});
event!(MenuBuilderOptionChooseEvent, MenuBuilderOptionChooseEventFields {
    player: EntityHandle,
    menu_id: i32,
    result: crate::ui::menu_builder::MenuResult
});
event!(TextInputEvent, TextInputEventFields { player: EntityHandle, text_input_id: i32, text: Option<String> });
event!(PlayerChatEvent, PlayerChatEventFields {
    player: EntityHandle,
    message: String
});
event!(ClientChatEvent, ClientChatEventFields { message: String });
event!(SectorCaptureEvent, SectorCaptureEventFields {
    sector: SectorRef,
    initial_capture: bool
});
event!(WithdrawEvent, WithdrawEventFields {
    tile: BuildingRef,
    player: EntityHandle,
    item: crate::ctype::ContentRef,
    amount: i32
});
event!(DepositEvent, DepositEventFields {
    tile: BuildingRef,
    player: EntityHandle,
    item: crate::ctype::ContentRef,
    amount: i32
});
event!(ConfigEvent, ConfigEventFields { tile: BuildingRef, player: Option<EntityHandle>, value: Object });
event!(TapEvent, TapEventFields {
    player: Option<EntityHandle>,
    tile: crate::world::TileRef});
event!(PickupEvent, PickupEventFields { carrier: crate::entities::unit_ref::UnitRef, unit: Option<crate::entities::unit_ref::UnitRef>, build: Option<BuildingRef> });
event!(PayloadDropEvent, PayloadDropEventFields { carrier: crate::entities::unit_ref::UnitRef, unit: Option<crate::entities::unit_ref::UnitRef>, build: Option<BuildingRef> });
event!(UnitControlEvent, UnitControlEventFields { player: EntityHandle, unit: Option<crate::entities::unit_ref::UnitRef> });
event!(BuildingCommandEvent, BuildingCommandEventFields {
    player: EntityHandle,
    building: BuildingRef,
    position: crate::world::command_building::CommandPositionRef
});
event!(GameOverEvent, GameOverEventFields { winner: TeamId });
event!(CoreChangeEvent, CoreChangeEventFields { core: BuildingRef });
event!(UnlockEvent, UnlockEventFields {
    content: ContentValue
});
event!(ResearchEvent, ResearchEventFields {
    content: ContentValue
});
event!(BlockBuildBeginEvent, BlockBuildBeginEventFields { tile: crate::world::TileRef, team: TeamId, unit: Option<crate::entities::unit_ref::UnitRef>, breaking: bool });
event!(BlockBuildEndEvent, BlockBuildEndEventFields { tile: crate::world::TileRef, team: TeamId, unit: Option<crate::entities::unit_ref::UnitRef>, breaking: bool, config: Object });
event!(BuildRotateEvent, BuildRotateEventFields { build: BuildingRef, unit: Option<crate::entities::unit_ref::UnitRef>, previous: i32 });
event!(BuildSelectEvent, BuildSelectEventFields {
    tile: crate::world::TileRef,
    team: TeamId,
    builder: crate::entities::unit_ref::UnitRef,
    breaking: bool
});
event!(BlockDestroyEvent, BlockDestroyEventFields {
    tile: super::building_events::SourceTileRef
});
event!(GeneratorPressureExplodeEvent, GeneratorPressureExplodeEventFields { build: BuildingRef });
event!(BuildingBulletDestroyEvent, BuildingBulletDestroyEventFields {
    build: Option<BuildingRef>,
    bullet: Option<EntityHandle>
});
impl Default for BuildingBulletDestroyEvent { fn default() -> Self { Self::new(None, None) } }
event!(UnitDestroyEvent, UnitDestroyEventFields {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitBulletDestroyEvent, UnitBulletDestroyEventFields {
    unit: Option<crate::entities::unit_ref::UnitRef>,
    bullet: Option<EntityHandle>
});
impl Default for UnitBulletDestroyEvent { fn default() -> Self { Self::new(None, None) } }
event!(UnitDrownEvent, UnitDrownEventFields {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitCreateEvent, UnitCreateEventFields { unit: crate::entities::unit_ref::UnitRef, spawner: Option<BuildingRef>, spawner_unit: Option<crate::entities::unit_ref::UnitRef> });
event!(UnitSpawnEvent, UnitSpawnEventFields {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitUnloadEvent, UnitUnloadEventFields {
    unit: crate::entities::unit_ref::UnitRef
});
event!(UnitChangeEvent, UnitChangeEventFields {
    player: EntityHandle,
    unit: Option<crate::entities::unit_ref::UnitRef>
});
event!(PlayerConnectionConfirmed, PlayerConnectionConfirmedFields { player: EntityHandle });
event!(ConnectionEvent, ConnectionEventFields {
    connection: crate::net::net_connection::NetConnectionRef
});
event!(ConnectPacketEvent, ConnectPacketEventFields {
    connection: crate::net::net_connection::NetConnectionRef,
    packet: crate::net::packets::ConnectPacketRef
});
event!(PlayerJoin, PlayerJoinFields { player: EntityHandle });
event!(PlayerConnect, PlayerConnectFields { player: EntityHandle });
event!(PlayerLeave, PlayerLeaveFields { player: EntityHandle});
event!(PlayerBanEvent, PlayerBanEventFields { player: Option<EntityHandle>, uuid: String });
event!(PlayerUnbanEvent, PlayerUnbanEventFields { player: Option<EntityHandle>, uuid: String });
event!(PlayerIpBanEvent, PlayerIpBanEventFields { ip: String });
event!(PlayerIpUnbanEvent, PlayerIpUnbanEventFields { ip: String });
event!(AdminRequestEvent, AdminRequestEventFields { player: EntityHandle, other: Option<EntityHandle>, action: crate::net::packets::AdminAction });

macro_rules! reusable_event {
    ($name:ident, $fields:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        event!($name, $fields { $($field: Option<$ty>,)* });
        impl Default for $name { fn default() -> Self { Self::new($( { let _ = stringify!($field); None } ),*) } }
        impl $name {
            pub fn set(&mut self, $($field: $ty),*) -> &mut Self {
                { let mut fields = self.data.borrow_mut(); $(fields.$field = Some($field);)* }
                self
            }
        }
    }
}
reusable_event!(BuildDamageEvent, BuildDamageEventFields {
    build: BuildingRef,
    source: EntityHandle
});
event!(BulletCreateEvent, BulletCreateEventFields { bullet: Option<EntityHandle> });
impl Default for BulletCreateEvent { fn default() -> Self { Self::new(None) } }
impl BulletCreateEvent {
    pub fn set(&mut self, bullet: Option<EntityHandle>) -> &mut Self {
        self.data.borrow_mut().bullet = bullet;
        self
    }
}
reusable_event!(TilePreChangeEvent, TilePreChangeEventFields { tile: crate::world::TileRef });
reusable_event!(TileChangeEvent, TileChangeEventFields { tile: crate::world::TileRef });
// Tile keeps one floor event and one overlay event and reuses them through
// nested dispatch. A handle clone shares their fields; no RefCell guard crosses
// Events.fire or a listener. The application's unique World owns these handles.
macro_rules! terrain_event {
    ($name:ident, $data:ident, $current:ident) => {
        #[derive(Debug, Default)]
        struct $data {
            tile: Option<crate::world::TileRef>,
            previous: Option<crate::ctype::ContentRef>,
            $current: Option<crate::ctype::ContentRef>,
        }
        #[derive(Clone, Debug, Default)]
        pub struct $name {
            data: std::rc::Rc<std::cell::RefCell<$data>>,
        }
        impl $name {
            pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.data) as usize }
            pub fn set_tile(&self, tile: Option<crate::world::TileRef>) { self.data.borrow_mut().tile = tile; }
            pub fn set_previous(&self, previous: Option<crate::ctype::ContentRef>) { self.data.borrow_mut().previous = previous; }
            pub fn set_current(&self, current: Option<crate::ctype::ContentRef>) { self.data.borrow_mut().$current = current; }
            pub fn set(
                &mut self,
                tile: crate::world::TileRef,
                previous: crate::ctype::ContentRef,
                $current: crate::ctype::ContentRef,
            ) -> &mut Self {
                {
                    let mut data = self.data.borrow_mut();
                    data.tile = Some(tile);
                    data.previous = Some(previous);
                    data.$current = Some($current);
                }
                self
            }
            pub fn tile(&self) -> Option<crate::world::TileRef> {
                self.data.borrow().tile.clone()
            }
            pub fn previous(&self) -> Option<crate::ctype::ContentRef> {
                self.data.borrow().previous.clone()
            }
            pub fn $current(&self) -> Option<crate::ctype::ContentRef> {
                self.data.borrow().$current.clone()
            }
        }
    };
}
terrain_event!(TileFloorChangeEvent, TileFloorChangeData, floor);
terrain_event!(TileOverlayChangeEvent, TileOverlayChangeData, overlay);

reusable_event!(BuildTeamChangeEvent, BuildTeamChangeEventFields {
    previous: TeamId,
    build: BuildingRef
});
reusable_event!(UnitDamageEvent, UnitDamageEventFields {
    unit: crate::entities::unit_ref::UnitRef,
    bullet: EntityHandle
});

event!(RulesLoadEvent, RulesLoadEventFields { rules: super::RulesRef, from_save: bool });
event!(SchematicCreateEvent, SchematicCreateEventFields { schematic: super::SchematicHandle });
event!(SectorLaunchLoadoutEvent, SectorLaunchLoadoutEventFields {
    sector: SectorRef,
    from: SectorRef,
    loadout: super::SchematicHandle,
});
event!(ClientPreConnectEvent, ClientPreConnectEventFields { host: crate::net::host::HostRef });
event!(DataPatchLoadEvent, DataPatchLoadEventFields { assets: crate::modding::data::AssetSeq });
