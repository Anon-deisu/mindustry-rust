// Source: core/src/mindustry/game/EventType.java
pub use super::game_state::StateChangeEvent;
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::Vec2,
    ctype::{ContentKey, ContentValue},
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
// These completed event families retain their original mutable event body.
macro_rules! shared_event {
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
// These completed event families retain their original mutable event body.
macro_rules! shared_event {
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
shared_event!(MenuBuilderOptionChooseEvent, MenuBuilderOptionChooseEventFields {
    player: EntityHandle,
    menu_id: i32,
    result: crate::ui::menu_builder::MenuResult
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
    player: Option<EntityId>,
    tile: TilePosition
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
event!(BuildRotateEvent { build: EntityId, unit: Option<EntityId>, previous: i32 });
event!(BuildSelectEvent {
    tile: TilePosition,
    team: TeamId,
    builder: EntityId,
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
event!(PlayerConnectionConfirmed { player: EntityHandle });
event!(PlayerJoin { player: EntityHandle });
event!(PlayerConnect { player: EntityHandle });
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
reusable_event!(TilePreChangeEvent { tile: crate::world::TileRef });
reusable_event!(TileChangeEvent { tile: crate::world::TileRef });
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

reusable_event!(BuildTeamChangeEvent {
    previous: TeamId,
    build: BuildingRef
});
reusable_event!(UnitDamageEvent {
    unit: crate::entities::unit_ref::UnitRef,
    bullet: EntityHandle
});

pub struct RulesLoadEvent<'a> {
    pub rules: &'a mut super::Rules,
    pub from_save: bool,
}
shared_event!(SchematicCreateEvent, SchematicCreateEventFields {
    schematic: super::SchematicHandle,
});
pub struct SectorLaunchLoadoutEvent {
    pub sector: SectorId,
    pub from: SectorId,
    pub loadout: super::SchematicHandle,
}
shared_event!(ClientPreConnectEvent, ClientPreConnectEventFields {
    host: crate::net::host::HostRef,
});
pub struct DataPatchLoadEvent<'a> {
    pub assets: &'a mut Vec<crate::modding::data::Asset>,
}
