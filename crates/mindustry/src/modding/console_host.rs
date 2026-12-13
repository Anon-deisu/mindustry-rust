// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java (injectConsoleVariables)
// Source: core/src/mindustry/entities/Units.java
// Sources: entities/comp/{StatusComp,UnitComp}.java and arc/struct/Bits.java
//! Canonical synchronous script receivers. Only reference handles enter the JS heap;
//! every body lookup uses the application's current World and RuntimeServices.
use super::script_host::{HostError, HostRuntime, HostValue};
use crate::{
    ContentId, TeamId,
    content::{TechTree, tech_tree::TechNodeRef},
    core::{Logic, runtime_context::RuntimeServices},
    ctype::{ContentRef, ContentType, ContentValue},
    entities::{UnitRef, entity_pool::EntityHandle},
    game::Team,
    world::{BuildingRef, TileRef, modules::ItemModule},
};

// global.js imports arc.util and mindustry.core before a live runtime is bound.
pub(super) const TIME_STATE_IMPORTS: &str = r#"
(() => {
    const core = Packages.mindustry.core ??= Object.create(null);
    for (const [name, pkg] of [["Time", Packages.arc.util], ["GameState", core]]) {
        const property = {enumerable: true, get: () => globalThis.__hostRoot(name)};
        Object.defineProperty(pkg, name, property);
        Object.defineProperty(globalThis, name, property);
    }
})();
"#;

#[derive(Clone, Debug)]
pub enum HostObject {
    Vars,
    Menus,
    Call,
    SoundsClass,
    Sound { id: crate::audio::SoundId, random: bool },
    LogicGlobals(super::console_global_vars_host::GlobalObject),
    LogicEntries(super::console_global_entries::EntryObject),
    Core,
    Application,
    Input,
    World,
    Units,
    TimeClass,
    GameStateClass,
    StateClass,
    State,
    Settings,
    Bundle,
    Net,
    NetClient,
    NetServer,
    Ui,
    Event(super::console_event_objects::ScriptEventObject),
    EventField(super::console_event_objects::EventFieldObject),
    Bullet(EntityHandle),
    CommandPosition(crate::world::command_building::CommandPositionRef),
    GameStateValue(crate::game::State),
    Events,
    TriggerClass,
    Trigger(crate::game::event_type::Trigger),
    EventTypeClass,
    EventClass(&'static str),
    FloorChange(crate::game::event_type::TileFloorChangeEvent),
    OverlayChange(crate::game::event_type::TileOverlayChangeEvent),
    FiClass,
    Fi(crate::arc::files::Fi),
    FiCollection(super::console_fi_collections::FiCollection),
    FileTypeClass,
    FileType(crate::arc::files::FileType),
    SchematicClass,
    SchematicTileClass,
    SchematicCollection(super::console_schematic_collections::SchematicCollectionObject),
    SchematicTile(crate::game::schematic::StileRef),
    ItemSeqIterator(super::console_item_seq_iterator::ItemSeqIterator),
    JsonClass,
    Json(super::console_json_host::SharedJson),
    JsonWriterClass,
    JsonWriter(super::console_json_host::SharedJsonWriter),
    StringWriterClass,
    StringWriter(super::console_json_host::SharedStringWriter),
    JsonOutputTypeClass,
    JsonOutputType(super::console_json_host::JsonOutputType),
    JsonValueClass,
    JsonValue(super::console_json_value::SharedJsonValue),
    JsonValueTypeClass,
    JsonValueType(super::console_json_value::JsonValueType),
    JsonReaderClass,
    JsonReader(super::console_json_value::SharedJsonReader),
    JsonValueIterator(super::console_json_value::SharedJsonIterator),
    ItemSeqClass,
    ItemSeq(super::console_item_seq_host::SharedItemSeq),
    RuleCollection(super::console_rule_children::RuleCollectionObject),
    SectorChild(super::console_sector_children::SectorChildObject),
    RuleIterator(super::console_rule_iterators::RuleIteratorObject),
    RuleEntry(super::console_rule_iterators::RuleEntryObject),
    RuleSequence(super::console_rule_iterators::RuleSequenceObject),
    ItemStackClass,
    ItemStack(crate::type_::ItemStackRef),
    ItemStackArray(crate::type_::ItemStackArrayRef),
    BlockRequirement(crate::type_::ItemStackRef),
    BlockRequirements(crate::type_::ItemStackArrayRef),
    BlockMeta(super::console_content_host::BlockMeta),
    ItemStackList(std::rc::Rc<std::cell::RefCell<Vec<Option<crate::type_::ItemStackRef>>>>),
    Groups,
    UnitGroup,
    PlayerGroup,
    TeamClass,
    Teams,
    TeamData(TeamId),
    // All access paths share this live Seq, including across event callbacks.
    TeamCores(TeamId),
    ContentLoader,
    ContentTypeClass,
    ContentType(ContentType),
    ContentConstants(ContentType),
    ContentSequence(ContentType),
    ContentTechNodes(ContentValue),
    ContentSet { owner: ContentValue, planets: bool },
    TechTree,
    TechNodes {
        owner: Option<TechNodeRef>,
        roots: bool,
    },
    Player(EntityHandle),
    Unit(UnitRef),
    UnitStatusBits(UnitRef),
    Team(TeamId),
    Building(BuildingRef),
    Tile(TileRef),
    Items(ItemModule),
    Content(ContentValue),
    ResourcePart(super::console_resource_host::ResourcePart),
    TechNode(TechNodeRef),
}
impl HostObject {
    pub fn identity_key(&self) -> String {
        match self {
            Self::Sound { id, .. } => format!("sound:{id}"),
            Self::LogicGlobals(value) => value.identity_key(),
            Self::LogicEntries(value) => value.identity_key(),
            Self::Event(v) => v.identity_key(),
            Self::EventField(v) => v.identity_key(),
            Self::Bullet(v) => format!("bullet:{}", v.allocation_id()),
            Self::CommandPosition(v) => format!("vec2:{}", std::rc::Rc::as_ptr(v) as usize),
            Self::Fi(v) => format!("fi:{}", v.allocation_id()),
            Self::FiCollection(value) => value.identity_key(),
            Self::FileType(v) => format!("filetype:{}", v.as_str()),
            Self::ItemSeqIterator(v) => v.identity_key(),
            Self::Json(v) => v.identity_key(),
            Self::JsonWriter(v) => v.identity_key(),
            Self::StringWriter(v) => v.identity_key(),
            Self::JsonOutputType(v) => format!("jsonoutputtype:{}", v.name()),
            Self::JsonValue(v) => v.identity_key(),
            Self::JsonValueType(v) => v.identity_key(),
            Self::JsonReader(v) => v.identity_key(),
            Self::JsonValueIterator(v) => v.identity_key(),
            Self::ItemSeq(v) => format!("itemseq:{}", v.allocation_id()),
            Self::RuleCollection(v) => v.identity_key(),
            Self::SchematicCollection(v) => v.identity_key(),
            Self::SchematicTile(v) => format!("stile:{}", std::rc::Rc::as_ptr(v) as usize),
            Self::SectorChild(v) => v.identity_key(),
            Self::RuleIterator(v) => v.identity_key(),
            Self::RuleEntry(v) => v.identity_key(),
            Self::RuleSequence(v) => v.identity_key(),
            Self::ItemStack(v) => format!("itemstack:{}", v.allocation_id()),
            Self::ItemStackArray(v) => format!("itemstackarray:{}", v.allocation_id()),
            // Keep read-only views distinct from writable TechNode and ItemStack proxies.
            Self::BlockRequirement(v) => format!("blockrequirement:{}", v.allocation_id()),
            Self::BlockRequirements(v) => format!("blockrequirements:{}", v.allocation_id()),
            Self::ItemStackList(v) => format!("itemstacklist:{}", std::rc::Rc::as_ptr(v) as usize),
            Self::FloorChange(v) => format!("floorchange:{}", v.allocation_id()),
            Self::OverlayChange(v) => format!("overlaychange:{}", v.allocation_id()),
            Self::Player(v) => format!("player:{}", v.allocation_id()),
            Self::Unit(v) => format!("unit:{}", v.object_id()),
            Self::UnitStatusBits(v) => format!("unitStatusBits:{}", v.object_id()),
            Self::Building(v) => format!("building:{}", v.object_id()),
            Self::Tile(v) => format!("tile:{}", v.object_id()),
            Self::Items(v) => format!("items:{}", v.allocation_id()),
            Self::ResourcePart(part) => part.identity_key(),
            Self::Content(v) => match v {
                ContentValue::Block(r)
                | ContentValue::Unit(r)
                | ContentValue::Weather(r)
                | ContentValue::TeamEntry(r)
                | ContentValue::Item(r)
                | ContentValue::Liquid(r)
                | ContentValue::Status(r) => format!("content:{}", r.object_id()),
                ContentValue::Other(k) => format!("content:{:?}:{}", k.content_type, k.id),
            },
            Self::TechNode(v) => format!("technode:{}", v.allocation_id()),
            Self::ContentTechNodes(v) => format!("techNodes:{}", Self::Content(v.clone()).identity_key()),
            Self::ContentSet { owner, planets } => format!(
                "contentSet:{planets}:{}", Self::Content(owner.clone()).identity_key()
            ),
            Self::TechNodes { owner, roots } => format!(
                "technodes:{}:{roots}",
                owner.as_ref().map_or(0, TechNodeRef::allocation_id)
            ),
            other => format!("singleton:{other:?}"),
        }
    }
    pub fn class_name(&self) -> &'static str {
        match self {
            Self::SoundsClass => "mindustry.gen.Sounds",
            Self::Sound { random: true, .. } => "arc.audio.RandomSound",
            Self::Sound { .. } => "arc.audio.Sound",
            Self::LogicGlobals(value) => value.class_name(),
            Self::LogicEntries(value) => value.class_name(),
            Self::Event(v) => v.full_name(),
            Self::EventField(v) => v.class_name(),
            Self::Bullet(_) => "mindustry.gen.Bullet",
            Self::CommandPosition(_) => "arc.math.geom.Vec2",
            Self::GameStateValue(_) => "mindustry.core.GameState.State",
            Self::Events => "arc.Events",
            Self::TriggerClass | Self::Trigger(_) => "mindustry.game.EventType.Trigger",
            Self::EventTypeClass => "mindustry.game.EventType",
            Self::EventClass("TileFloorChangeEvent") => {
                "mindustry.game.EventType.TileFloorChangeEvent"
            }
            Self::EventClass("TileOverlayChangeEvent") => {
                "mindustry.game.EventType.TileOverlayChangeEvent"
            }
            Self::EventClass(name) => super::console_event_objects::class_full_name(name).unwrap(),
            Self::FloorChange(_) => "mindustry.game.EventType.TileFloorChangeEvent",
            Self::OverlayChange(_) => "mindustry.game.EventType.TileOverlayChangeEvent",
            Self::FiClass | Self::Fi(_) => "arc.files.Fi",
            Self::FiCollection(value) => value.class_name(),
            Self::FileTypeClass | Self::FileType(_) => "arc.Files.FileType",
            Self::ItemSeqIterator(v) => v.class_name(),
            Self::JsonClass | Self::Json(_) => "arc.util.serialization.Json",
            Self::JsonWriterClass | Self::JsonWriter(_) => "arc.util.serialization.JsonWriter",
            Self::StringWriterClass | Self::StringWriter(_) => "java.io.StringWriter",
            Self::JsonOutputTypeClass | Self::JsonOutputType(_) => "arc.util.serialization.JsonWriter.OutputType",
            Self::JsonValueClass | Self::JsonValue(_) => "arc.util.serialization.JsonValue",
            Self::JsonValueTypeClass | Self::JsonValueType(_) => "arc.util.serialization.JsonValue.ValueType",
            Self::JsonReaderClass | Self::JsonReader(_) => "arc.util.serialization.JsonReader",
            Self::JsonValueIterator(v) => v.class_name(),
            Self::ItemSeqClass | Self::ItemSeq(_) => "mindustry.type.ItemSeq",
            Self::RuleCollection(v) => v.class_name(),
            Self::SchematicClass => "mindustry.game.Schematic",
            Self::SchematicTileClass | Self::SchematicTile(_) => "mindustry.game.Schematic.Stile",
            Self::SchematicCollection(v) => v.class_name(),
            Self::SectorChild(v) => v.class_name(),
            Self::RuleIterator(v) => v.class_name(),
            Self::RuleEntry(v) => v.class_name(),
            Self::RuleSequence(_) => "arc.struct.Seq",
            Self::ItemStackClass | Self::ItemStack(_) | Self::BlockRequirement(_) => "mindustry.type.ItemStack",
            Self::ItemStackArray(_) | Self::BlockRequirements(_) => "mindustry.type.ItemStack[]",
            Self::BlockMeta(meta) => meta.class_name(),
            Self::ItemStackList(_) => "arc.struct.Seq",
            Self::Vars => "mindustry.Vars",
            Self::Menus => "mindustry.ui.Menus",
            Self::Call => "mindustry.gen.Call",
            Self::Core => "arc.Core",
            Self::Application => "arc.Application",
            Self::Input => "arc.Input",
            Self::World => "mindustry.core.World",
            Self::Units => "mindustry.entities.Units",
            Self::TimeClass => "arc.util.Time",
            Self::GameStateClass | Self::State => "mindustry.core.GameState",
            Self::StateClass => "mindustry.core.GameState.State",
            Self::Settings => "arc.Settings",
            Self::Bundle => "arc.util.I18NBundle",
            Self::Net => "mindustry.net.Net",
            Self::NetClient => "mindustry.core.NetClient",
            Self::NetServer => "mindustry.core.NetServer",
            Self::Ui => "mindustry.core.UI",
            Self::Groups => "mindustry.gen.Groups",
            Self::UnitGroup | Self::PlayerGroup => "mindustry.entities.EntityGroup",
            Self::TeamClass | Self::Team(_) => "mindustry.game.Team",
            Self::Teams => "mindustry.game.Teams",
            Self::TeamData(_) => "mindustry.game.Teams.TeamData",
            Self::TeamCores(_) => "arc.struct.Seq",
            Self::ContentLoader => "mindustry.core.ContentLoader",
            Self::ContentTypeClass | Self::ContentType(_) => "mindustry.ctype.ContentType",
            Self::ContentSequence(_) => "arc.struct.Seq",
            Self::ContentConstants(ContentType::Item) => "mindustry.content.Items",
            Self::ContentConstants(ContentType::Block) => "mindustry.content.Blocks",
            Self::ContentConstants(ContentType::Unit) => "mindustry.content.UnitTypes",
            Self::ContentConstants(ContentType::Liquid) => "mindustry.content.Liquids",
            Self::ContentConstants(_) => "mindustry.content.StatusEffects",
            Self::TechNodes { .. } | Self::ContentTechNodes(_) => "arc.struct.Seq",
            Self::ContentSet { .. } => "arc.struct.ObjectSet",
            Self::TechTree => "mindustry.content.TechTree",
            Self::Player(_) => "mindustry.gen.Player",
            Self::Unit(_) => "mindustry.gen.Unit",
            Self::UnitStatusBits(_) => "arc.struct.Bits",
            Self::Building(_) => "mindustry.gen.Building",
            Self::Tile(_) => "mindustry.world.Tile",
            Self::Items(_) => "mindustry.world.modules.ItemModule",
            Self::ResourcePart(part) => part.class_name(),
            Self::Content(ContentValue::Item(_)) => "mindustry.type.Item",
            Self::Content(ContentValue::Liquid(_)) => "mindustry.type.Liquid",
            Self::Content(ContentValue::Block(_)) => "mindustry.world.Block",
            Self::Content(ContentValue::Unit(_)) => "mindustry.type.UnitType",
            Self::Content(ContentValue::Status(_)) => "mindustry.type.StatusEffect",
            Self::Content(ContentValue::Other(key)) if key.content_type == ContentType::Planet => "mindustry.type.Planet",
            Self::Content(_) => "mindustry.ctype.UnlockableContent",
            Self::TechNode(_) => "mindustry.content.TechTree.TechNode",
        }
    }
    pub fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::SoundsClass => super::patch_assets::VANILLA_SOUNDS,
            Self::LogicGlobals(value) => value.fields(),
            Self::LogicEntries(value) => value.fields(),
            Self::Event(v) => v.fields(),
            Self::EventField(v) => v.fields(),
            Self::Bullet(_) => &[
                "id", "x", "y", "team", "damage", "time", "lifetime", "hitSize", "absorbed", "hit",
            ],
            Self::CommandPosition(_) => &["x", "y"],
            Self::EventTypeClass => &["Trigger", "TileFloorChangeEvent", "TileOverlayChangeEvent"],
            Self::FloorChange(_) => &["tile", "previous", "floor"],
            Self::OverlayChange(_) => &["tile", "previous", "overlay"],
            Self::FileTypeClass => super::console_fi_host::FILE_TYPE_FIELDS,
            Self::FiCollection(value) => value.fields(),
            Self::JsonWriterClass => &["OutputType"],
            Self::JsonOutputTypeClass => &["json", "javascript", "minimal"],
            Self::JsonValueClass => super::console_json_value::class_fields(),
            Self::JsonValue(v) => v.fields(),
            Self::JsonValueTypeClass => super::console_json_value::type_class_fields(),
            Self::ItemSeq(_) => &["total"],
            Self::RuleCollection(v) => v.fields(),
            Self::SchematicClass => &["Stile"],
            Self::SchematicTile(_) => super::console_schematic_collections::tile_fields(),
            Self::SchematicCollection(v) => v.fields(),
            Self::SectorChild(v) => v.fields(),
            Self::RuleIterator(_) => &[],
            Self::RuleEntry(_) => &["key", "value"],
            Self::RuleSequence(_) => &["size"],
            Self::ItemStackClass => &["empty"],
            Self::ItemStack(_) | Self::BlockRequirement(_) => &["item", "amount"],
            Self::ItemStackArray(_) | Self::BlockRequirements(_) => &["length"],
            Self::BlockMeta(meta) => meta.fields(),
            Self::ItemStackList(_) => &["size"],
            Self::Vars => &[
                "player", "world", "state", "content", "net", "netClient", "netServer", "ui",
                "tilesize", "headless", "mobile", "clientLoaded", "ios", "android", "logicVars",
            ],
            Self::Core => &["app", "input", "settings", "bundle"],
            Self::TimeClass => &[
                "time", "delta", "globalTime", "toSeconds", "toMinutes", "toHours", "nanosPerMilli",
            ],
            Self::GameStateClass => &["State"],
            Self::StateClass => &["paused", "playing", "menu"],
            Self::State => &[
                "wave", "wavetime", "tick", "updateId", "gameOver", "afterGameOver", "won",
                "serverTps", "enemies", "rules", "teams",
            ],
            Self::Groups => &["unit", "player"],
            Self::TeamClass => &[
                "derelict",
                "sharded",
                "crux",
                "malis",
                "green",
                "blue",
                "neoplastic",
                "all",
                "baseTeams",
            ],
            Self::Team(_) => &["id", "name", "emoji", "color", "palette", "palettei", "hasPalette"],
            Self::TeamData(_) => &["team", "cores"],
            Self::TeamCores(_) => &["size"],
            Self::Player(_) => &[
                "id", "x", "y", "name", "admin", "typing", "shooting", "boosting", "mouseX",
                "mouseY",
            ],
            Self::Unit(_) => &[
                "id",
                "x",
                "y",
                "rotation",
                "health",
                "maxHealth",
                "shield",
                "dead",
                "team",
                "type",
                "ammo",
                "elevation",
                "hitSize",
                "flag",
                "stack",
                "itemTime",
                "updateBuilding",
                "buildAlpha",
                "speedMultiplier",
                "damageMultiplier",
                "healthMultiplier",
                "reloadMultiplier",
                "buildSpeedMultiplier",
                "dragMultiplier",
                "armorOverride",
                "disarmed",
            ],
            Self::Building(_) => &[
                "id",
                "x",
                "y",
                "health",
                "maxHealth",
                "dead",
                "team",
                "block",
                "tile",
                "items",
                "enabled",
                "efficiency",
                "rotation",
            ],
            Self::Tile(_) => &["x", "y", "build", "data"],
            Self::ResourcePart(part) => part.fields(),
            Self::Content(ContentValue::Item(_)) => super::console_resource_host::ITEM_FIELDS,
            Self::Content(ContentValue::Liquid(_)) => super::console_resource_host::LIQUID_FIELDS,
            Self::Content(ContentValue::Block(_)) => super::console_content_host::BLOCK_FIELDS,
            Self::Content(ContentValue::Other(key)) if key.content_type == ContentType::Planet =>
                super::console_content_host::PLANET_FIELDS,
            Self::Content(ContentValue::Unit(_)) => super::console_content_host::UNIT_FIELDS,
            Self::Content(ContentValue::Weather(_)) => super::console_content_host::WEATHER_FIELDS,
            Self::Content(ContentValue::Status(_)) => super::console_content_host::STATUS_FIELDS,
            Self::Content(ContentValue::Other(key)) if key.content_type == ContentType::Sector =>
                super::console_content_host::PRESET_FIELDS,
            Self::Content(value) if super::console_content_host::is_unlockable(value.key().content_type) =>
                super::console_content_host::UNLOCKABLE_FIELDS,
            Self::Content(_) => &["id", "name"],
            Self::ContentTypeClass => &[
                "item",
                "block",
                "mech_UNUSED",
                "bullet",
                "liquid",
                "status",
                "unit",
                "weather",
                "effect_UNUSED",
                "sector",
                "loadout_UNUSED",
                "typeid_UNUSED",
                "error",
                "planet",
                "ammo_UNUSED",
                "team",
                "unitCommand",
                "unitStance",
            ],
            Self::TechTree => &["all", "roots"],
            Self::TechNodes { .. } | Self::ContentTechNodes(_) | Self::ContentSet { .. }
            | Self::ContentSequence(_) => &["size"],
            Self::TechNode(_) => &[
                "depth",
                "name",
                "planet",
                "requiresUnlock",
                "parent",
                "rootNode",
                "content",
                "children",
                "requirements",
                "finishedRequirements",
            ],
            _ => &[],
        }
    }
    pub fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::SoundsClass => &["getSound", "getSoundId", "registerSound", "unregisterSound"],
            Self::LogicGlobals(value) => value.methods(),
            Self::LogicEntries(value) => value.methods(),
            Self::Event(v) => v.methods(),
            Self::EventField(v) => v.methods(),
            Self::EventClass(_) => &["<init>"],
            Self::GameStateValue(_) => &["name", "ordinal"],
            Self::CommandPosition(_) => &["set", "add", "sub", "len", "len2"],
            Self::Bullet(_) => &["rotation", "isAdded"],
            Self::Events => &["__run", "__on", "__remove", "__clear", "__fire"],
            Self::Menus => &[
                "__registerMenu", "__registerMenuBuilder", "__registerTextInput",
                "menu", "followUpMenu", "hideFollowUpMenu", "textInput",
            ],
            Self::Call => super::console_menu_outgoing::METHODS,
            Self::Trigger(_) => &["name", "ordinal"],
            Self::FiClass => &["<init>", "get"],
            Self::Fi(_) => super::console_fi_host::FI_METHODS,
            Self::FiCollection(value) => value.methods(),
            Self::FileTypeClass => &["values", "valueOf"],
            Self::FileType(_) => &["name", "ordinal", "toString"],
            Self::ItemSeqIterator(v) => v.methods(),
            Self::JsonClass | Self::JsonWriterClass | Self::StringWriterClass | Self::JsonReaderClass => &["<init>"],
            Self::Json(v) => v.methods(),
            Self::JsonWriter(v) => v.methods(),
            Self::StringWriter(v) => v.methods(),
            Self::JsonOutputType(_) => &["name", "ordinal", "toString", "quoteName", "quoteValue"],
            Self::JsonValueClass => super::console_json_value::class_methods(),
            Self::JsonValue(v) => v.methods(),
            Self::JsonValueType(v) => v.methods(),
            Self::JsonReader(v) => v.methods(),
            Self::JsonValueIterator(v) => v.methods(),
            Self::ItemSeqClass => &["<init>"],
            Self::ItemSeq(value) => value.methods(),
            Self::RuleCollection(v) => v.methods(),
            Self::SchematicClass | Self::SchematicTileClass => &["<init>"],
            Self::SchematicTile(_) => super::console_schematic_collections::tile_methods(),
            Self::SchematicCollection(v) => v.methods(),
            Self::SectorChild(v) => v.methods(),
            Self::RuleIterator(v) => v.methods(),
            Self::RuleEntry(_) => &["toString"],
            Self::RuleSequence(v) => v.methods(),
            Self::ItemStackClass => &["<init>", "with", "list", "mult", "copy"],
            Self::ItemStack(_) => &["set", "copy", "equals", "compareTo", "toString"],
            Self::ItemStackArray(_) => &["get", "set", "__references"],
            Self::BlockRequirement(_) => &["copy", "equals", "compareTo", "toString"],
            Self::BlockRequirements(_) => &["get", "__references"],
            Self::BlockMeta(meta) => meta.methods(),
            Self::ItemStackList(_) => &[
                "get",
                "set",
                "add",
                "remove",
                "clear",
                "isEmpty",
                "__references",
            ],
            Self::Input => &["mouseWorldX", "mouseWorldY"],
            Self::Application => &["isDesktop", "isHeadless", "isMobile", "isAndroid", "isIOS", "__post"],
            Self::World => &[
                "width", "height", "unitWidth", "unitHeight", "floor", "floorWorld", "tileBuilding",
                "solid", "wallSolid", "wallSolidFull", "passable", "isAccessible", "isGenerating",
                "isInvalidMap", "conv", "unconv", "packArray",
                "tile",
                "tileWorld",
                "build",
                "buildWorld",
                "toTile",
            ],
            Self::Units => &["__closestCandidates", "__targetable", "__inFogTo"],
            Self::TimeClass => &["getInternalTime", "millis"],
            Self::State => &[
                "isMenu", "isPlaying", "isPaused", "isGame", "isEditor", "isCampaign",
                "hasSector", "hasSpawns", "getSector", "getState", "is",
            ],
            Self::Settings => &[
                "getBool",
                "getInt",
                "getFloat",
                "getString",
                "put",
                "remove",
            ],
            Self::Bundle => &["get", "has"],
            Self::Net => &["active", "client", "server"],
            Self::NetClient => &[
                "isConnecting", "getPing", "resetTimeout", "beginConnecting", "setQuiet",
                "isEntityUsed", "addRemovedEntity", "clearRemovedEntity", "disconnectQuietly",
                "disconnectNoReset",
            ],
            Self::NetServer => &["fixName", "checkColor", "isWaitingForPlayers", "votesRequired"],
            Self::Ui => &[
                "showInfo", "showErrorMessage", "showText", "showInfoToast", "showInfoPopup",
                "hasAnnouncement", "announce",
            ],
            Self::TeamClass => &["get"],
            Self::Team(_) => &[
                "localized", "coloredName", "data", "core", "cores", "items", "active", "isAlive",
            ],
            Self::Teams => &["get", "cores", "playerCores"],
            Self::TeamData(_) => &["hasCore", "noCores", "isAlive", "core"],
            Self::TeamCores(_) => &[
                "get", "first", "firstOpt", "peek", "isEmpty", "any", "contains",
            ],
            Self::Player(_) => &["unit", "team", "core", "dead", "set", "isLocal", "isAdded"],
            Self::UnitStatusBits(_) => &[
                "get", "isEmpty", "length", "nextSetBit", "intersects", "containsAll", "equals", "hashCode",
            ],
            Self::Unit(_) => &[
                "set",
                "heal",
                "healFract",
                "damage",
                "remove",
                "kill",
                "isValid",
                "isAdded",
                "isFlying",
                "isGrounded",
                "isPlayer",
                "isAI",
                "getDuration",
                "hasEffect",
                "statusBits",
                "sense",
                "isImmune",
                "isBoss",
                "within",
                "dst2",
                "item", "itemCapacity", "clearItem", "hasItem",
                "acceptsItem", "addItem", "maxAccepted",
            ],
            Self::Building(_) => &[
                "heal", "healthf", "damaged", "isValid", "isAdded", "pos", "tileX", "tileY",
            ],
            Self::Tile(_) => &[
                "pos", "worldx", "worldy", "block", "floor", "overlay", "team",
            ],
            Self::Items(_) => &[
                "get", "set", "add", "remove", "clear", "total", "any", "empty", "has", "first",
                "take",
            ],
            Self::UnitGroup | Self::PlayerGroup => &[
                "size",
                "getByID",
                "index",
                "__references",
                "__eachBegin",
                "__eachNext",
                "__eachCurrent",
            ],
            Self::ContentLoader => &[
                "getLastAdded", "getContentMap", "byName",
                "getBy",
                "getByName",
                "getByID",
                "items",
                "item",
                "blocks",
                "block",
                "units",
                "unit",
                "liquids",
                "liquid",
                "statusEffects",
                "statusEffect",
                "weathers",
                "weather",
                "sectors",
                "sector",
                "planets",
                "planet",
                "bullets",
                "bullet",
                "unitCommands",
                "unitCommand",
                "unitStances",
                "unitStance",
            ],
            Self::ResourcePart(part) => part.methods(),
            Self::Content(ContentValue::Liquid(_)) => super::console_resource_host::LIQUID_METHODS,
            Self::Content(ContentValue::Block(_)) => super::console_content_host::BLOCK_METHODS,
            Self::Content(ContentValue::Other(key)) if key.content_type == ContentType::Planet =>
                super::console_content_host::PLANET_METHODS,
            Self::Content(ContentValue::Unit(_)) => super::console_content_host::UNIT_METHODS,
            Self::Content(ContentValue::Status(_)) => super::console_content_host::STATUS_METHODS,
            Self::Content(value) if super::console_content_host::is_unlockable(value.key().content_type) =>
                super::console_content_host::UNLOCKABLE_METHODS,
            Self::Content(_) => &["getContentType"],
            Self::ContentType(_) => &["ordinal", "name"],
            Self::TechNode(_) => &["localizedName", "save", "reset", "remove"],
            Self::ContentSet { .. } => &["isEmpty", "notEmpty", "any", "contains", "get"],
            Self::TechNodes { .. } | Self::ContentTechNodes(_) | Self::ContentSequence(_) => {
                &["get", "isEmpty", "contains", "__references"]
            }
            _ => &[],
        }
    }
}

pub struct ConsoleRuntime<'runtime, 'services> {
    pub logic: &'runtime mut Logic,
    pub services: &'runtime mut RuntimeServices<'services>,
    pub mouse_world: (f32, f32),
}

/// The same canonical parts, reborrowed either from Logic or from a synchronous
/// SimulationEventContext. Detached receivers are searched before owning stores.
pub(super) struct RuntimeParts<'a> {
    pub combat: &'a mut crate::entities::CombatWorld,
    pub detached_bullets: Vec<&'a mut crate::entities::comp::Bullet>,
    pub world: &'a mut crate::core::World,
    pub units: &'a mut crate::entities::UnitWorld,
    pub players: &'a mut crate::entities::PlayerWorld,
    pub state: &'a mut crate::game::GameState,
    pub time: crate::arc::util::Time,
    pub fog: &'a mut crate::game::FogControl,
    pub weather: &'a mut crate::entities::WeatherWorld,
    pub detached_units: Vec<&'a mut crate::entities::Unit>,
    pub detached_buildings: Vec<&'a mut crate::world::Building>,
}
pub(super) struct ScriptRuntimeServices<'a> {
    pub registry: &'a crate::content::ContentRegistry,
    pub schematics: Option<&'a mut crate::game::SchematicsLibrary>,
    pub schematic_errors: Option<&'a mut crate::ui::notifications::ErrorMessage>,
    pub schematic_preview: Option<&'a mut dyn crate::graphics::schematic_renderer::SchematicPreviewHost>,
    pub planets: &'a mut [crate::type_::Planet],
    pub presets: &'a [crate::type_::SectorPreset],
    pub universe: &'a crate::game::Universe,
    pub settings: &'a mut crate::arc::settings::Settings,
    pub net: &'a mut crate::net::Net,
    pub net_client: Option<&'a mut crate::core::net_client::NetClient>,
    pub net_server: &'a mut crate::core::net_server::NetServer,
    pub announcements: Option<crate::ui::announcements::Announcements>,
    pub announcement_text: Option<crate::ui::announcements::AnnouncementText<'a>>,
    pub mobile: bool,
    pub script_events: super::console_event_host::ScriptEventRegistry,
    pub bundle: &'a crate::ui::bundle::Bundle,
    pub headless: bool,
    pub local_player_id: Option<crate::EntityId>,
}
pub(super) struct CanonicalRuntime<'a> {
    pub logic: RuntimeParts<'a>,
    pub services: ScriptRuntimeServices<'a>,
    pub mouse_world: (f32, f32),
    pub tech_tree: &'a mut TechTree,
}
impl RuntimeParts<'_> {
    fn bullet(&self, reference: &EntityHandle) -> &crate::entities::comp::Bullet {
        if let Some(bullet) = self
            .detached_bullets
            .iter()
            .find(|bullet| bullet.identity.ptr_eq(reference))
        {
            return bullet;
        }
        self.combat.captured_bullet_ref(reference)
    }
    fn bullet_mut(&mut self, reference: &EntityHandle) -> &mut crate::entities::comp::Bullet {
        if let Some(bullet) = self
            .detached_bullets
            .iter_mut()
            .find(|bullet| bullet.identity.ptr_eq(reference))
        {
            return bullet;
        }
        self.combat.captured_bullet_mut(reference)
    }
    pub fn unit(&self, reference: &UnitRef) -> &crate::entities::Unit {
        let detached: Vec<_> = self.detached_units.iter().map(|v| &**v).collect();
        self.units
            .resolve_ref_with_detached(self.world, reference, &detached)
    }
    pub fn unit_mut(&mut self, reference: &UnitRef) -> &mut crate::entities::Unit {
        for unit in &mut self.detached_units {
            if let Some(found) = crate::entities::unit_ref::find_in_unit_mut(unit, reference) {
                return found;
            }
        }
        self.units.resolve_ref_mut(self.world, reference, None)
    }
    pub fn building(&self, reference: &BuildingRef) -> &crate::world::Building {
        let buildings: Vec<_> = self.detached_buildings.iter().map(|v| &**v).collect();
        let units: Vec<_> = self.detached_units.iter().map(|v| &**v).collect();
        self.world.resolve_building_ref_with_detached(
            self.units,
            reference,
            &buildings,
            &units,
            &[],
        )
    }
    pub fn building_mut(&mut self, reference: &BuildingRef) -> &mut crate::world::Building {
        for building in &mut self.detached_buildings {
            if building.reference == *reference {
                return building;
            }
        }
        self.world
            .resolve_building_ref_mut(self.units, reference, None)
    }
}
impl ConsoleRuntime<'_, '_> {
    fn with_canonical<R>(&mut self, action: impl FnOnce(&mut CanonicalRuntime<'_>) -> R) -> R {
        let mut tree = self.services.script_tech_tree.borrow_mut();
        let mut runtime = CanonicalRuntime {
            logic: RuntimeParts {
                combat: &mut self.logic.combat,
                detached_bullets: Vec::new(),
                world: &mut self.logic.world,
                units: &mut self.logic.units,
                players: &mut self.logic.players,
                state: &mut self.logic.state,
                time: self.logic.time,
                fog: &mut self.logic.fog,
                weather: &mut self.logic.weather,
                detached_units: Vec::new(),
                detached_buildings: Vec::new(),
            },
            services: ScriptRuntimeServices {
                registry: self.services.registry,
                schematics: self.services.schematics.as_deref_mut(),
                schematic_errors: self.services.schematic_errors.as_deref_mut(),
                schematic_preview: self.services.marker_graphics.as_mut()
                    .map(|graphics| graphics.schematic_previews()),
                planets: self.services.planets,
                presets: self.services.presets,
                universe: &*self.services.universe,
                settings: self.services.settings,
                net: self.services.net,
                net_client: self.services.net_client.as_deref_mut(),
                net_server: self.services.net_server,
                announcements: self.services.announcements.clone(),
                announcement_text: self.services.announcement_text,
                mobile: self.services.logic_text.mobile,
                script_events: self.services.script_events.clone(),
                bundle: self.services.logic_text.bundle,
                headless: self.services.headless,
                local_player_id: self.services.local_player_id,
            },
            mouse_world: self.mouse_world,
            tech_tree: &mut tree,
        };
        action(&mut runtime)
    }
}
impl HostRuntime for ConsoleRuntime<'_, '_> {
    fn root(&mut self, name: &str) -> Result<HostValue, HostError> {
        self.with_canonical(|runtime| runtime.root(name))
    }
    fn get(&mut self, object: &HostObject, name: &str) -> Result<HostValue, HostError> {
        self.with_canonical(|runtime| runtime.get(object, name))
    }
    fn set(&mut self, object: &HostObject, name: &str, value: HostValue) -> Result<(), HostError> {
        self.with_canonical(|runtime| runtime.set(object, name, value))
    }
    fn call(
        &mut self,
        object: &HostObject,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if matches!((object, name), (HostObject::Events, "__fire"))
            || matches!((object, name), (HostObject::Player(_), "unit")) && !args.is_empty()
            || matches!(
                (object, name),
                (HostObject::Unit(_), "remove" | "kill" | "damage")
            )
        {
            let logic = &mut *self.logic;
            let mut frame = crate::core::runtime_context::UnitFrameContext {
                event_owners: crate::core::simulation_events::EventOwners::default(),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                services: self.services,
            };
            match (object, name) {
                (HostObject::Events, "__fire") => {
                    frame.with_script_event_context(
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        |bus, context| {
                            super::console_event_host::EventRuntime { context, bus }
                                .call(object, name, args)
                        },
                    )?;
                }
                (HostObject::Player(reference), "unit") => {
                    let next = match argument(args, 0)? {
                        HostValue::Null => None,
                        HostValue::Object(HostObject::Unit(v)) => Some(v.clone()),
                        _ => return Err(error("Player.unit expects Unit or null")),
                    };
                    frame
                        .set_player_unit(
                            &mut logic.world,
                            &mut logic.units,
                            &mut logic.combat,
                            reference,
                            next,
                        )
                        .map_err(|e| error(e.to_string()))?;
                }
                (HostObject::Unit(reference), "remove") => logic.units.remove_ref(
                    &mut logic.world,
                    &mut logic.combat,
                    frame.services,
                    reference,
                    None,
                ),
                (HostObject::Unit(reference), "kill") => {
                    crate::entities::UnitCombatAccess::new(&mut logic.units)
                        .kill_ref(
                            &mut logic.world,
                            &mut logic.combat,
                            &mut frame,
                            reference,
                            None,
                        )
                        .map_err(|e| error(e.to_string()))?
                }
                (HostObject::Unit(reference), "damage") => {
                    crate::entities::UnitCombatAccess::new(&mut logic.units)
                        .damage_ref_with_effect_frame(
                            &mut logic.world,
                            &mut logic.combat,
                            &mut frame,
                            reference,
                            num(args, 0)?,
                            true,
                            None,
                        )
                        .map_err(|e| error(e.to_string()))?
                }
                _ => unreachable!(),
            }
            return Ok(HostValue::Undefined);
        }
        if let HostObject::Fi(file) = object {
            if super::console_fi_callbacks::METHODS.contains(&name) {
                let events = self.services.script_events.clone();
                return super::console_fi_callbacks::call(file, &events, name, args, self);
            }
        }
        if matches!(object, HostObject::Menus) && name != "toString" {
            if super::console_menu_outgoing::METHODS.contains(&name) {
                return super::console_menu_outgoing::local_call(
                    &mut self.services.script_events.menus(), self.services.headless, name, args,
                );
            }
            return self.services.script_events.menu_call(name, args);
        }
        if matches!(object, HostObject::Events) && name != "toString" {
            return self
                .services
                .script_events
                .call(&self.services.events, name, args);
        }
        self.with_canonical(|runtime| runtime.call(object, name, args))
    }
}

pub(super) fn error(message: impl Into<String>) -> HostError {
    HostError::new(message.into())
}
pub(super) fn missing(object: &HostObject, name: &str) -> HostError {
    error(format!(
        "{} has no bound member '{name}'",
        object.class_name()
    ))
}
pub(super) fn number(value: &HostValue) -> Result<f64, HostError> {
    match value {
        HostValue::Number(v) => Ok(*v),
        _ => Err(error("Expected a number")),
    }
}
pub(super) fn boolean(value: &HostValue) -> Result<bool, HostError> {
    match value {
        HostValue::Bool(v) => Ok(*v),
        _ => Err(error("Expected a boolean")),
    }
}
pub(super) fn string(value: &HostValue) -> Result<&str, HostError> {
    match value {
        HostValue::String(v) => Ok(v),
        _ => Err(error("Expected a string")),
    }
}
pub(super) fn argument(args: &[HostValue], index: usize) -> Result<&HostValue, HostError> {
    args.get(index)
        .ok_or_else(|| error(format!("Missing argument {}", index + 1)))
}
pub(super) fn num(args: &[HostValue], index: usize) -> Result<f32, HostError> {
    Ok(number(argument(args, index)?)? as f32)
}
pub(super) fn team(value: &HostValue) -> Result<TeamId, HostError> {
    match value {
        HostValue::Object(HostObject::Team(v)) => Ok(*v),
        _ => Err(error("Expected Team")),
    }
}
pub(super) fn item(value: &HostValue) -> Result<ContentId, HostError> {
    match value {
        HostValue::Object(HostObject::Content(v)) if v.key().content_type == ContentType::Item => {
            Ok(v.public_key().id)
        }
        HostValue::Number(v) => Ok(*v as ContentId),
        _ => Err(error("Expected Item or item index")),
    }
}
pub(super) fn object(value: HostObject) -> HostValue {
    HostValue::Object(value)
}
pub(super) fn nullable<T>(value: Option<T>, wrap: impl FnOnce(T) -> HostObject) -> HostValue {
    value.map_or(HostValue::Null, |v| object(wrap(v)))
}
fn status_arg(args: &[HostValue]) -> Result<&crate::type_::StatusEffectRef, HostError> {
    match args {
        [HostValue::Object(HostObject::Content(ContentValue::Status(effect)))] => Ok(effect),
        _ => Err(error("Expected one StatusEffect")),
    }
}

// Bits.hashCode folds words up to and including length() >>> 6.
fn status_bits_hash(unit: &crate::entities::Unit) -> u32 {
    let length = unit.applied.iter().max().map_or(0, |&id| id as usize + 1);
    let mut words = vec![0u64; (length >> 6) + 1];
    for &id in &unit.applied {
        words[id as usize >> 6] |= 1u64 << (id & 63);
    }
    words.into_iter().fold(0u32, |hash, word| {
        hash.wrapping_mul(127).wrapping_add((word ^ (word >> 32)) as u32)
    })
}

fn n(value: impl Into<f64>) -> HostValue {
    HostValue::Number(value.into())
}
fn b(value: bool) -> HostValue {
    HostValue::Bool(value)
}
fn s(value: impl Into<String>) -> HostValue {
    HostValue::String(value.into())
}

impl HostRuntime for CanonicalRuntime<'_> {
    fn root(&mut self, name: &str) -> Result<HostValue, HostError> {
        Ok(object(match name {
            "Events" => HostObject::Events,
            "Trigger" => HostObject::TriggerClass,
            "EventType" => HostObject::EventTypeClass,
            "Gamemode" => HostObject::EventField(super::console_event_objects::EventFieldObject::GamemodeClass),
            "DataAssetType" => HostObject::EventField(
                super::console_event_objects::EventFieldObject::DataAssetTypeClass,
            ),
            "AdminAction" => HostObject::EventField(
                super::console_event_objects::EventFieldObject::AdminActionClass,
            ),
            "MenuResult" => HostObject::EventField(
                super::console_event_objects::EventFieldObject::MenuResultClass,
            ),
            "Json" => HostObject::JsonClass,
            "JsonWriter" => HostObject::JsonWriterClass,
            "StringWriter" => HostObject::StringWriterClass,
            "JsonValue" => HostObject::JsonValueClass,
            "JsonReader" => HostObject::JsonReaderClass,
            "ItemSeq" => HostObject::ItemSeqClass,
            "SectorInfo" => HostObject::SectorChild(super::console_sector_children::SectorChildObject::InfoClass),
            "ExportStat" => HostObject::SectorChild(super::console_sector_children::SectorChildObject::ExportStatClass),
            "Schematic" => HostObject::SchematicClass,
            "Fi" => HostObject::FiClass,
            "FileType" => HostObject::FileTypeClass,
            "ItemStack" => HostObject::ItemStackClass,
            "Vars" => HostObject::Vars,
            "Time" => HostObject::TimeClass,
            "GameState" => HostObject::GameStateClass,
            "Menus" => HostObject::Menus,
            "Call" => HostObject::Call,
            "Sounds" => HostObject::SoundsClass,
            "GlobalVars" => HostObject::LogicGlobals(super::console_global_vars_host::GlobalObject::GlobalsClass),
            "LVar" => HostObject::LogicGlobals(super::console_global_vars_host::GlobalObject::VarClass),
            "VarEntry" => HostObject::LogicEntries(super::console_global_entries::EntryObject::EntryClass),
            "Core" => HostObject::Core,
            "Units" => HostObject::Units,
            "Team" => HostObject::TeamClass,
            "Groups" => HostObject::Groups,
            "ContentType" => HostObject::ContentTypeClass,
            "Category" => HostObject::BlockMeta(super::console_content_host::BlockMeta::CategoryClass),
            "BlockGroup" => HostObject::BlockMeta(super::console_content_host::BlockMeta::GroupClass),
            "BuildVisibility" => HostObject::BlockMeta(super::console_content_host::BlockMeta::VisibilityClass),
            "TechTree" => HostObject::TechTree,
            "Items" => HostObject::ContentConstants(ContentType::Item),
            "Blocks" => HostObject::ContentConstants(ContentType::Block),
            "UnitTypes" => HostObject::ContentConstants(ContentType::Unit),
            "Liquids" => HostObject::ContentConstants(ContentType::Liquid),
            "StatusEffects" => HostObject::ContentConstants(ContentType::Status),
            _ => return Err(error(format!("Unknown host root '{name}'"))),
        }))
    }
    fn get(&mut self, receiver: &HostObject, name: &str) -> Result<HostValue, HostError> {
        use HostObject::*;
        Ok(match receiver {
            SoundsClass => {
                if !super::patch_assets::VANILLA_SOUNDS.contains(&name) {
                    return Err(missing(receiver, name));
                }
                self.sound_value(self.logic.world.declared_sounds.reference(name))
            },
            ResourcePart(part) => part.get(self, name)?,
            LogicGlobals(value) => value.get(self, name)?,
            LogicEntries(value) => value.get(name)?,
            RuleCollection(value) => value.get(name)?,
            FileTypeClass => super::console_fi_host::type_field(name)?,
            FiCollection(value) => value.get(name)?,
            SchematicClass if name == "Stile" => object(SchematicTileClass),
            SchematicCollection(value) => value.get(name)?,
            SchematicTile(value) => super::console_schematic_collections::tile_get(value, name)?,
            SectorChild(value) => value.get(self, name)?,
            RuleIterator(value) => value.get(name)?,
            RuleEntry(value) => value.get(name)?,
            RuleSequence(value) => value.get(name)?,
            Json(value) => value.get(name)?,
            JsonWriter(value) => value.get(name)?,
            StringWriter(value) => value.get(name)?,
            JsonWriterClass if name == "OutputType" => object(JsonOutputTypeClass),
            JsonOutputTypeClass => super::console_json_host::output_class_get(name)?,
            JsonValueClass => super::console_json_value::class_get(name)?,
            JsonValue(value) => value.get(name)?,
            JsonValueTypeClass => super::console_json_value::type_class_get(name)?,
            ItemSeq(value) => value.get(name)?,
            EventField(super::console_event_objects::EventFieldObject::Rules(rules))
                if name == "sector" => self.sector_key_value(rules.borrow().sector),
            EventField(super::console_event_objects::EventFieldObject::Sector(sector))
                if matches!(name, "planet" | "preset" | "shieldTarget") => self.sector_link(sector, name),
            EventField(value) => value.get(name)?,
            CommandPosition(reference) => {
                let value = reference.borrow();
                match name {
                    "x" => n(value.x),
                    "y" => n(value.y),
                    _ => return Err(missing(receiver, name)),
                }
            }
            Bullet(reference) => {
                let value = self.logic.bullet(reference);
                match name {
                    "id" => n(value.id),
                    "x" => n(value.x),
                    "y" => n(value.y),
                    "team" => object(Team(value.team)),
                    "damage" => n(value.damage),
                    "time" => n(value.time),
                    "lifetime" => n(value.lifetime),
                    "hitSize" => n(value.hit_size),
                    "absorbed" => b(value.absorbed),
                    "hit" => b(value.hit),
                    _ => return Err(missing(receiver, name)),
                }
            }
            Events | TriggerClass | Trigger(_) | EventTypeClass | EventClass(_) | Event(_)
            | FloorChange(_) | OverlayChange(_) => {
                return super::console_event_host::event_get(receiver, name);
            }
            Vars => match name {
                "player" => nullable(
                    self.services
                        .local_player_id
                        .map(|id| self.logic.players.players[&id].reference.clone()),
                    Player,
                ),
                "logicVars" => object(LogicGlobals(super::console_global_vars_host::GlobalObject::Globals)),
                "world" => object(World),
                "state" => object(State),
                "content" => object(ContentLoader),
                "net" => object(Net),
                "netClient" => if self.services.net_client.is_some() { object(NetClient) } else { HostValue::Null },
                "netServer" => object(NetServer),
                "ui" => if self.services.headless { HostValue::Null } else { object(Ui) },
                "mobile" => b(self.services.mobile),
                "clientLoaded" => b(self.services.script_events.client_loaded()),
                "ios" => b(cfg!(target_os = "ios")),
                "android" => b(cfg!(target_os = "android")),
                "tilesize" => n(crate::world::TILE_SIZE),
                "headless" => b(self.services.headless),
                _ => return Err(missing(receiver, name)),
            },
            Core => match name {
                "app" => object(Application),
                "input" => object(Input),
                "settings" => object(Settings),
                "bundle" => object(Bundle),
                _ => return Err(missing(receiver, name)),
            },
            Groups => match name {
                "unit" => object(UnitGroup),
                "player" => object(PlayerGroup),
                _ => return Err(missing(receiver, name)),
            },
            TeamClass => match name {
                "all" | "baseTeams" => {
                    let teams: &[crate::game::Team] = if name == "all" {
                        crate::game::Team::all()
                    } else {
                        crate::game::Team::base_teams()
                    };
                    HostValue::Array(teams.iter().map(|t| object(Team(t.id))).collect())
                }
                _ => object(Team(match name {
                    "derelict" => 0,
                    "sharded" => 1,
                    "crux" => 2,
                    "malis" => 3,
                    "green" => 4,
                    "blue" => 5,
                    "neoplastic" => 6,
                    _ => return Err(missing(receiver, name)),
                })),
            },
            Team(id) => {
                use super::console_resource_host::ResourcePart::{TeamColor, TeamPalette};
                let t = crate::game::Team::get(i32::from(*id));
                match name {
                    "id" => n(t.id),
                    "name" => s(t.name.clone()),
                    "emoji" => s(t.emoji().clone()),
                    "color" => object(ResourcePart(TeamColor(*id))),
                    "palette" => HostValue::Array(
                        (0..t.palette.len())
                            .map(|i| object(ResourcePart(TeamPalette(*id, i))))
                            .collect(),
                    ),
                    "palettei" => HostValue::Array(t.palettei.into_iter().map(n).collect()),
                    "hasPalette" => b(t.has_palette),
                    _ => return Err(missing(receiver, name)),
                }
            }
            TeamData(id) => match name {
                "team" => object(Team(*id)),
                "cores" => object(TeamCores(*id)),
                _ => return Err(missing(receiver, name)),
            },
            TeamCores(id) if name == "size" => n(self.logic.state.teams.cores(*id).len() as i32),
            Player(reference) => {
                let p = self.logic.players.resolve_handle(reference);
                match name {
                    "id" => n(p.id),
                    "x" => n(p.x),
                    "y" => n(p.y),
                    "name" => p.name.clone().map_or(HostValue::Null, s),
                    "admin" => b(p.admin),
                    "typing" => b(p.typing),
                    "shooting" => b(p.shooting),
                    "boosting" => b(p.boosting),
                    "mouseX" => n(p.mouse_x),
                    "mouseY" => n(p.mouse_y),
                    _ => return Err(missing(receiver, name)),
                }
            }
            Unit(reference) => {
                let u = self.logic.unit(reference);
                match name {
                    "id" => n(u.id),
                    "x" => n(u.x),
                    "y" => n(u.y),
                    "rotation" => n(u.rotation),
                    "health" => n(u.health),
                    "maxHealth" => n(u.max_health),
                    "shield" => n(u.shield_comp.shield),
                    "dead" => b(u.dead),
                    "team" => object(Team(u.team)),
                    "type" => object(Content(ContentValue::Unit(u.type_ref().clone()))),
                    "ammo" => n(u.ammo),
                    "elevation" => n(u.elevation),
                    "hitSize" => n(u.hit_size),
                    "flag" => n(u.flag),
                    "stack" => object(ItemStack(u.stack.clone())),
                    "itemTime" => n(u.item_time),
                    "updateBuilding" => b(u.update_building),
                    "buildAlpha" => n(u.build_alpha),
                    "speedMultiplier" => n(u.speed_multiplier),
                    "damageMultiplier" => n(u.damage_multiplier),
                    "healthMultiplier" => n(u.health_multiplier),
                    "reloadMultiplier" => n(u.reload_multiplier),
                    "buildSpeedMultiplier" => n(u.build_speed_multiplier),
                    "dragMultiplier" => n(u.drag_multiplier),
                    "armorOverride" => n(u.armor_override),
                    "disarmed" => b(u.disarmed),
                    _ => return Err(missing(receiver, name)),
                }
            }
            Building(reference) => {
                let v = self.logic.building(reference);
                match name {
                    "id" => n(v.id),
                    "x" => n(v.x),
                    "y" => n(v.y),
                    "health" => n(v.health),
                    "maxHealth" => n(v.max_health),
                    "dead" => b(v.dead),
                    "team" => object(Team(v.team)),
                    "block" => object(Content(ContentValue::Block(v.block.clone()))),
                    "tile" => nullable(v.tile_ref_opt().cloned(), Tile),
                    "items" => nullable(v.items.clone(), Items),
                    "enabled" => b(v.enabled),
                    "efficiency" => n(v.efficiency),
                    "rotation" => n(v.rotation),
                    _ => return Err(missing(receiver, name)),
                }
            }
            Tile(reference) => {
                let v = self.logic.world.resolve_tile(reference);
                match name {
                    "x" => n(v.x),
                    "y" => n(v.y),
                    "build" => nullable(v.build.clone(), Building),
                    "data" => n(v.data),
                    _ => return Err(missing(receiver, name)),
                }
            }
            TimeClass => {
                use crate::arc::util::time;
                match name {
                    "time" => n(self.logic.time.time),
                    "delta" => n(self.logic.time.delta),
                    "globalTime" => n(self.logic.time.global_time),
                    "toSeconds" => n(time::TO_SECONDS),
                    "toMinutes" => n(time::TO_MINUTES),
                    "toHours" => n(time::TO_HOURS),
                    "nanosPerMilli" => n(time::NANOS_PER_MILLI as f64),
                    _ => return Err(missing(receiver, name)),
                }
            }
            GameStateClass if name == "State" => object(StateClass),
            StateClass => object(GameStateValue(match name {
                "paused" => crate::game::State::Paused,
                "playing" => crate::game::State::Playing,
                "menu" => crate::game::State::Menu,
                _ => return Err(missing(receiver, name)),
            })),
            State => {
                let v = &self.logic.state;
                match name {
                    "wave" => n(v.wave),
                    "wavetime" => n(v.wavetime),
                    "tick" => n(v.tick),
                    "updateId" => n(v.update_id as f64),
                    "gameOver" => b(v.game_over),
                    "afterGameOver" => b(v.after_game_over),
                    "won" => b(v.won),
                    "serverTps" => n(v.server_tps),
                    "enemies" => n(v.enemies),
                    "teams" => object(Teams),
                    "rules" => object(EventField(
                        super::console_event_objects::EventFieldObject::Rules(v.rules.clone()),
                    )),
                    _ => return Err(missing(receiver, name)),
                }
            }
            Content(_)
            | ContentLoader
            | ContentConstants(_)
            | ContentType(_)
            | ContentTypeClass
            | BlockMeta(_)
            | BlockRequirement(_)
            | BlockRequirements(_)
            | ContentSequence(_)
            | ContentTechNodes(_)
            | ContentSet { .. }
            | TechTree
            | TechNode(_)
            | TechNodes { .. }
            | ItemStackClass
            | ItemStack(_)
            | ItemStackArray(_)
            | ItemStackList(_) => return self.content_get(receiver, name),
            _ => return Err(missing(receiver, name)),
        })
    }
    fn set(
        &mut self,
        receiver: &HostObject,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        use HostObject::*;
        match receiver {
            LogicGlobals(field) => return field.set(self, name, value),
            LogicEntries(field) => return field.set(name, value),
            FiCollection(field) => return field.set(name, value),
            RuleCollection(field) => return field.set(name, value),
            SchematicCollection(field) => return field.set(name, value),
            SchematicTile(tile) => return super::console_schematic_collections::tile_set(tile, name, value),
            SectorChild(field) => return field.set(name, value),
            RuleIterator(field) => return field.set(name, value),
            RuleEntry(field) => return field.set(name, value),
            RuleSequence(field) => return field.set(name, value),
            Json(receiver) => return receiver.set(name, value),
            JsonWriter(receiver) => return receiver.set(name, value),
            StringWriter(receiver) => return receiver.set(name, value),
            JsonValue(receiver) => return receiver.set(name, value),
            ItemSeq(sequence) => return sequence.set(name, value),
            EventField(super::console_event_objects::EventFieldObject::Rules(rules))
                if name == "sector" => {
                rules.borrow_mut().sector = match value {
                    HostValue::Null => None,
                    HostValue::Object(EventField(
                        super::console_event_objects::EventFieldObject::Sector(sector),
                    )) => Some(sector.key()),
                    _ => return Err(error("Rules.sector expects Sector or null")),
                };
                return Ok(());
            }
            EventField(field) => return field.set(name, value),
            CommandPosition(reference) => {
                let mut target = reference.borrow_mut();
                match name {
                    "x" => target.x = number(&value)? as f32,
                    "y" => target.y = number(&value)? as f32,
                    _ => return Err(missing(receiver, name)),
                }
            }
            Bullet(reference) => {
                let target = self.logic.bullet_mut(reference);
                match name {
                    "x" => target.x = number(&value)? as f32,
                    "y" => target.y = number(&value)? as f32,
                    "team" => target.team = team(&value)?,
                    "damage" => target.damage = number(&value)? as f32,
                    "time" => target.time = number(&value)? as f32,
                    "lifetime" => target.lifetime = number(&value)? as f32,
                    "hitSize" => target.hit_size = number(&value)? as f32,
                    "absorbed" => target.absorbed = boolean(&value)?,
                    "hit" => target.hit = boolean(&value)?,
                    _ => return Err(missing(receiver, name)),
                }
            }
            Event(_) | FloorChange(_) | OverlayChange(_) => {
                return super::console_event_host::event_set(receiver, name, value);
            }
            Player(reference) => {
                let p = self.logic.players.resolve_handle_mut(reference);
                match name {
                    "x" => p.x = number(&value)? as f32,
                    "y" => p.y = number(&value)? as f32,
                    "name" => {
                        p.name = match value {
                            HostValue::Null => None,
                            v => Some(string(&v)?.into()),
                        }
                    }
                    "admin" => p.admin = boolean(&value)?,
                    "typing" => p.typing = boolean(&value)?,
                    "shooting" => p.shooting = boolean(&value)?,
                    "boosting" => p.boosting = boolean(&value)?,
                    "mouseX" => p.mouse_x = number(&value)? as f32,
                    "mouseY" => p.mouse_y = number(&value)? as f32,
                    _ => return Err(missing(receiver, name)),
                }
            }
            Unit(reference) => {
                let u = self.logic.unit_mut(reference);
                match name {
                    "x" => u.x = number(&value)? as f32,
                    "y" => u.y = number(&value)? as f32,
                    "rotation" => u.rotation = number(&value)? as f32,
                    "health" => u.health = number(&value)? as f32,
                    "maxHealth" => u.max_health = number(&value)? as f32,
                    "shield" => u.shield_comp.shield = number(&value)? as f32,
                    "dead" => u.dead = boolean(&value)?,
                    "team" => u.team = team(&value)?,
                    "ammo" => u.ammo = number(&value)? as f32,
                    "elevation" => u.elevation = number(&value)? as f32,
                    "hitSize" => u.hit_size = number(&value)? as f32,
                    "flag" => u.flag = number(&value)?,
                    "itemTime" => u.item_time = number(&value)? as f32,
                    "stack" => {
                        let HostValue::Object(HostObject::ItemStack(stack)) = value else {
                            return Err(error("Expected ItemStack"));
                        };
                        u.stack = stack;
                    }
                    _ => return Err(missing(receiver, name)),
                }
            }
            Building(reference) => {
                let v = self.logic.building_mut(reference);
                match name {
                    "health" => v.health = number(&value)? as f32,
                    "maxHealth" => v.max_health = number(&value)? as f32,
                    "enabled" => v.enabled = boolean(&value)?,
                    "efficiency" => v.efficiency = number(&value)? as f32,
                    "rotation" => v.rotation = number(&value)? as i32,
                    _ => return Err(missing(receiver, name)),
                }
            }
            Tile(reference) => {
                let v = self.logic.world.resolve_tile_mut(reference);
                match name {
                    "data" => v.data = number(&value)? as i8,
                    _ => return Err(missing(receiver, name)),
                }
            }
            State => {
                let v = &mut self.logic.state;
                match name {
                    "wave" => v.wave = number(&value)? as i32,
                    "wavetime" => v.wavetime = number(&value)? as f32,
                    "tick" => v.tick = number(&value)?,
                    "gameOver" => v.game_over = boolean(&value)?,
                    "enemies" => v.enemies = number(&value)? as i32,
                    _ => return Err(missing(receiver, name)),
                }
            }
            Content(_) | TechNode(_) | ItemStack(_) | ItemStackArray(_) | ItemStackList(_) => {
                return self.content_set(receiver, name, value);
            }
            _ => return Err(missing(receiver, name)),
        }
        Ok(())
    }
    fn call(
        &mut self,
        receiver: &HostObject,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostObject::*;
        if matches!(receiver, SoundsClass) && name != "toString" {
            let expected = if name == "registerSound" { 2 } else { 1 };
            if args.len() != expected { return Err(error(format!("Sounds.{name} expects {expected} arguments"))); }
            return match name {
                "getSound" => Ok(self.sound_value(self.logic.world.declared_sounds.sound_from_registry(number(&args[0])? as i32))),
                "getSoundId" | "registerSound" | "unregisterSound" => {
                    let id = match &args[0] {
                        HostValue::Object(Sound { id, .. }) => *id,
                        _ => return Err(error("Expected Sound")),
                    };
                    match name {
                        "registerSound" => {
                            self.logic.world.declared_sounds.register_sound(id, number(&args[1])? as i32);
                            Ok(HostValue::Undefined)
                        },
                        "unregisterSound" => {
                            self.logic.world.declared_sounds.unregister_sound(id);
                            Ok(HostValue::Undefined)
                        },
                        _ => Ok(n(self.logic.world.declared_sounds.registered_sound_id(id))),
                    }
                },
                _ => Err(missing(receiver, name)),
            };
        }
        if let LogicGlobals(value) = receiver {
            if name != "toString" { return value.call(self, name, args); }
        }
        if let LogicEntries(value) = receiver { return value.call(name, args); }
        if let FiCollection(value) = receiver { return value.call(name, args); }
        if let RuleCollection(value) = receiver {
            return value.call(self, name, args);
        }
        if let RuleIterator(value) = receiver {
            if name != "toString" { return value.call(self, name, args); }
        }
        if let RuleSequence(value) = receiver { return value.call(self, name, args); }
        if name == "toString" {
            return self.to_string(receiver).map(s);
        }
        match receiver {
            EventField(super::console_event_objects::EventFieldObject::Configuration(
                super::console_event_objects::ConfigurationObject::UnitBox(value),
            )) if name == "unbox" => {
                if !args.is_empty() {
                    return Err(error("UnitBox.unbox expects no arguments"));
                }
                Ok(nullable(self.logic.units.unit_ref(*value.borrow()), Unit))
            }
            ResourcePart(part) => part.call(self, name, args),
            Call => super::console_menu_outgoing::call(self.services.net, name, args),
            FiClass | Fi(_) | FileTypeClass | FileType(_) =>
                super::console_fi_host::call(receiver, name, args),
            SchematicClass | SchematicTileClass => self.schematic_class_call(receiver, name, args),
            SchematicCollection(value) => value.call(name, args),
            SchematicTile(value) => super::console_schematic_collections::tile_call(value, name, args),
            SectorChild(value) => value.call(self, name, args),
            ItemSeqIterator(value) => value.call(name, args),
            JsonClass => super::console_json_host::json_class_call(self, name, args),
            Json(value) => value.call(self, name, args),
            JsonWriterClass => super::console_json_host::writer_class_call(self, name, args),
            JsonWriter(value) => value.call(self, name, args),
            StringWriterClass => super::console_json_host::string_writer_class_call(self, name, args),
            StringWriter(value) => value.call(self, name, args),
            JsonOutputType(value) => super::console_json_host::output_call(*value, name, args),
            JsonValueClass => super::console_json_value::class_call(name, args),
            JsonValue(value) => value.call(name, args),
            JsonValueType(value) => value.call(name, args),
            JsonReaderClass => super::console_json_value::reader_class_call(name, args),
            JsonReader(value) => value.call(name, args),
            JsonValueIterator(value) => value.call(name, args),
            ItemSeqClass => super::console_item_seq_host::class_call(self, name, args),
            ItemSeq(value) => value.call(self, name, args),
            EventField(super::console_event_objects::EventFieldObject::Schematic(value))
                if super::console_schematic_host::SCHEMATIC_RUNTIME_METHODS.contains(&name) =>
                self.schematic_call(value, name, args),
            EventField(super::console_event_objects::EventFieldObject::Sector(value))
                if super::console_sector_children::SECTOR_NEAR_METHODS.contains(&name) =>
                self.sector_near_call(value, name, args),
            EventField(super::console_event_objects::EventFieldObject::Sector(value))
                if super::console_sector_host::SECTOR_RUNTIME_METHODS.contains(&name) =>
                self.sector_call(value, name, args),
            EventField(value) => value.call(name, args),
            Event(_) | EventClass(_) | Trigger(_) => {
                super::console_event_host::event_call(receiver, name, args)
            }
            GameStateValue(value) => Ok(match name {
                "ordinal" => n(*value as u8),
                "name" => s(match value {
                    crate::game::State::Paused => "paused",
                    crate::game::State::Playing => "playing",
                    crate::game::State::Menu => "menu",
                }),
                _ => return Err(missing(receiver, name)),
            }),
            Bullet(reference) => {
                let value = self.logic.bullet(reference);
                Ok(match name {
                    "rotation" => n(value.rotation()),
                    "isAdded" => b(value.added),
                    _ => return Err(missing(receiver, name)),
                })
            }
            CommandPosition(reference) => {
                let mut value = reference.borrow_mut();
                Ok(match name {
                    "set" => {
                        value.x = num(args, 0)?;
                        value.y = num(args, 1)?;
                        object(receiver.clone())
                    }
                    "add" => {
                        value.x += num(args, 0)?;
                        value.y += num(args, 1)?;
                        object(receiver.clone())
                    }
                    "sub" => {
                        value.x -= num(args, 0)?;
                        value.y -= num(args, 1)?;
                        object(receiver.clone())
                    }
                    "len" => n((value.x * value.x + value.y * value.y).sqrt()),
                    "len2" => n(value.x * value.x + value.y * value.y),
                    _ => return Err(missing(receiver, name)),
                })
            }
            Input if self.services.headless => Err(error("NullPointerException: Core.camera")),
            Input => Ok(match name {
                "mouseWorldX" => n(self.mouse_world.0),
                "mouseWorldY" => n(self.mouse_world.1),
                _ => return Err(missing(receiver, name)),
            }),
            Application => Ok(match (name, args) {
                ("isDesktop", []) => b(!self.services.headless && !self.services.mobile),
                ("isHeadless", []) => b(self.services.headless),
                ("isMobile", []) => b(self.services.mobile),
                ("isAndroid", []) => b(cfg!(target_os = "android")),
                ("isIOS", []) => b(cfg!(target_os = "ios")),
                ("__post", [callback]) => {
                    self.services.script_events.post(self.logic.world, number(callback)? as u64);
                    HostValue::Undefined
                }
                _ => return Err(missing(receiver, name)),
            }),
            NetClient => {
                let client = self.services.net_client.as_deref_mut()
                    .ok_or_else(|| error("NullPointerException: Vars.netClient"))?;
                match (name, args) {
                    ("isConnecting", []) => return Ok(b(client.is_connecting())),
                    ("getPing", []) => return Ok(n(client.get_ping())),
                    ("isEntityUsed", [id]) => return Ok(b(client.is_entity_used(number(id)? as crate::EntityId))),
                    ("addRemovedEntity", [id]) => client.add_removed_entity(number(id)? as crate::EntityId),
                    ("clearRemovedEntity", [id]) => client.clear_removed_entity(number(id)? as crate::EntityId),
                    ("resetTimeout", []) => client.reset_timeout(),
                    ("beginConnecting", []) => client.begin_connecting(),
                    ("setQuiet", []) => client.set_quiet(),
                    ("disconnectQuietly", []) => client.disconnect_quietly(self.services.net).map_err(|e| error(e.to_string()))?,
                    ("disconnectNoReset", []) => client.disconnect_no_reset(self.services.net).map_err(|e| error(e.to_string()))?,
                    _ => return Err(missing(receiver, name)),
                }
                Ok(HostValue::Undefined)
            }
            NetServer => Ok(match (name, args) {
                ("fixName", [value]) => s(crate::core::net_server::fix_name(string(value)?)),
                ("checkColor", [value]) => s(crate::core::net_server::check_color(string(value)?)),
                ("votesRequired", []) => n(if self.logic.players.player_group.size() > 4 { 3 } else { 2 }),
                ("isWaitingForPlayers", []) => {
                    let state = &mut *self.logic.state;
                    let rules = state.rules.borrow();
                    b(!state.is_menu() && rules.pvp && !state.game_over &&
                        state.teams.get_active(&rules).iter()
                            .filter(|&&team| self.logic.players.iter_group().any(|player| player.team == team))
                            .count() < 2)
                }
                _ => return Err(missing(receiver, name)),
            }),
            Ui => self.ui_call(name, args),
            ContentLoader if name == "getLastAdded" => Ok(nullable(
                self.services.registry.last_added().map(|key| self.services.registry.value(key)), Content,
            )),
            ContentLoader if name == "getContentMap" => Ok(HostValue::Array(
                crate::ctype::ContentType::ALL.into_iter().map(|kind| object(ContentSequence(kind))).collect(),
            )),
            World => Ok(match name {
                "unitWidth" => n(self.logic.world.unit_width()),
                "unitHeight" => n(self.logic.world.unit_height()),
                "isGenerating" => b(self.logic.world.is_generating()),
                "isInvalidMap" => b(self.logic.world.is_invalid_map()),
                "conv" => n(crate::core::World::conv(num(args, 0)?)),
                "unconv" => n(crate::core::World::unconv(num(args, 0)?)),
                "tile" if args.len() == 1 => nullable(self.logic.world.tile_ref_at(number(&args[0])? as i32), Tile),
                "build" if args.len() == 1 => nullable(self.logic.world.current_build_ref(number(&args[0])? as i32), Building),
                "floor" | "floorWorld" => {
                    let tile = if name == "floor" {
                        self.logic.world.tile(num(args, 0)? as i32, num(args, 1)? as i32)
                    } else {
                        self.logic.world.tile_world(num(args, 0)?, num(args, 1)?)
                    };
                    let floor = tile.map_or_else(
                        || self.services.registry.block_builtin_reference(crate::content::Blocks::AIR),
                        |tile| tile.floor.clone(),
                    );
                    object(Content(ContentValue::Block(floor)))
                }
                "solid" | "wallSolid" | "wallSolidFull" | "isAccessible" | "passable" | "tileBuilding" | "packArray" => {
                    let x = num(args, 0)? as i32;
                    let y = num(args, 1)? as i32;
                    let world = &self.logic.world;
                    match name {
                        "solid" => b(world.solid(x, y)),
                        "wallSolid" => b(world.wall_solid(x, y)),
                        "wallSolidFull" => b(world.wall_solid_full(x, y)),
                        "isAccessible" => b(world.is_accessible(x, y)),
                        "passable" => b(world.passable(x, y)),
                        "tileBuilding" => nullable(world.tile_building(x, y).map(|v| v.object_ref()), Tile),
                        "packArray" => n(world.pack_array(x, y)),
                        _ => unreachable!(),
                    }
                }
                "width" => n(self.logic.world.width()),
                "height" => n(self.logic.world.height()),
                "toTile" => n(crate::core::World::to_tile(num(args, 0)?)),
                "tile" => nullable(
                    self.logic
                        .world
                        .tile(num(args, 0)? as i32, num(args, 1)? as i32)
                        .map(|v| v.object_ref()),
                    Tile,
                ),
                "tileWorld" => nullable(
                    self.logic
                        .world
                        .tile_world(num(args, 0)?, num(args, 1)?)
                        .map(|v| v.object_ref()),
                    Tile,
                ),
                "build" => nullable(
                    self.logic
                        .world
                        .build(num(args, 0)? as i32, num(args, 1)? as i32)
                        .map(|v| v.object_ref()),
                    Building,
                ),
                "buildWorld" => nullable(
                    self.logic
                        .world
                        .build_world(num(args, 0)?, num(args, 1)?)
                        .map(|v| v.object_ref()),
                    Building,
                ),
                _ => return Err(missing(receiver, name)),
            }),
            Player(reference) => self.player_call(reference, name, args),
            Unit(reference) if super::console_unit_items::UNIT_ITEM_METHODS.contains(&name) =>
                self.unit_items_call(reference, name, args),
            Unit(reference) => self.unit_call(reference, name, args),
            UnitStatusBits(reference) => {
                let unit = self.logic.unit(reference);
                let bits = &unit.applied;
                Ok(match (name, args) {
                    ("get", [index]) => {
                        let index = number(index)? as i32;
                        b(index >= 0 && ContentId::try_from(index).is_ok_and(|id| bits.contains(&id)))
                    }
                    ("isEmpty", []) => b(bits.is_empty()),
                    ("length", []) => n(bits.iter().max().map_or(0, |&id| i32::from(id) + 1)),
                    ("nextSetBit", [from]) => {
                        let start = number(from)? as i32;
                        n(bits.iter().map(|&id| i32::from(id))
                            .filter(|&id| start >= 0 && id >= start).min().unwrap_or(-1))
                    }
                    ("intersects", [HostValue::Object(UnitStatusBits(other))]) =>
                        b(!bits.is_disjoint(&self.logic.unit(other).applied)),
                    ("containsAll", [HostValue::Object(UnitStatusBits(other))]) =>
                        b(bits.is_superset(&self.logic.unit(other).applied)),
                    ("equals", [HostValue::Object(UnitStatusBits(other))]) =>
                        b(bits == &self.logic.unit(other).applied),
                    ("equals", [_]) => b(false),
                    ("hashCode", []) => n(status_bits_hash(unit) as i32),
                    _ => return Err(missing(receiver, name)),
                })
            }
            Building(reference) => self.building_call(reference, name, args),
            Tile(reference) => self.tile_call(reference, name, args),
            TeamClass => match (name, args) {
                ("get", [id]) => Ok(object(Team(crate::game::Team::get(number(id)? as i32).id))),
                _ => Err(missing(receiver, name)),
            },
            Team(id) => self.team_call(*id, name, args),
            Teams => Ok(match (name, args) {
                ("get", [value]) => object(TeamData(team(value)?)),
                ("cores", [value]) => object(TeamCores(team(value)?)),
                ("playerCores", []) => {
                    object(TeamCores(self.logic.state.rules.borrow().default_team))
                }
                _ => return Err(missing(receiver, name)),
            }),
            TeamData(id) => Ok(match (name, args) {
                ("hasCore" | "isAlive", []) => {
                    b(crate::game::Team::get(i32::from(*id)).is_alive(&self.logic.state.teams))
                }
                ("noCores", []) => b(self.logic.state.teams.cores(*id).is_empty()),
                ("core", []) => nullable(self.logic.state.teams.cores(*id).first().cloned(), Building),
                _ => return Err(missing(receiver, name)),
            }),
            TeamCores(id) => {
                let cores = self.logic.state.teams.cores(*id);
                Ok(match (name, args) {
                    ("get", [index]) => {
                        let index = number(index)? as i32;
                        let core = cores.get(index as usize).ok_or_else(|| {
                            error(format!("Core index {index} out of bounds for size {}", cores.len()))
                        })?;
                        object(Building(core.clone()))
                    }
                    ("first" | "peek", []) => {
                        let core = if name == "first" { cores.first() } else { cores.last() };
                        object(Building(core.ok_or_else(|| error("Array is empty."))?.clone()))
                    }
                    ("firstOpt", []) => nullable(cores.first().cloned(), Building),
                    ("isEmpty", []) => b(cores.is_empty()),
                    ("any", []) => b(!cores.is_empty()),
                    ("contains", [value] | [value, HostValue::Bool(_)]) => {
                        b(matches!(value, HostValue::Object(Building(core)) if cores.contains(core)))
                    }
                    _ => return Err(missing(receiver, name)),
                })
            }
            Items(module) => self.items_call(module, name, args),
            Units => self.units_call(name, args),
            UnitGroup | PlayerGroup => self.group_call(receiver, name, args),
            TimeClass => {
                if !args.is_empty() {
                    return Err(error(format!("Time.{name} expects no arguments")));
                }
                Ok(match name {
                    "getInternalTime" => n(self.logic.time.internal_time()),
                    "millis" => n(crate::arc::util::Time::millis() as f64),
                    _ => return Err(missing(receiver, name)),
                })
            }
            State => Ok(match name {
                "isMenu" => b(self.logic.state.is_menu()),
                "isPlaying" => b(self.logic.state.is_playing()),
                "isPaused" => b(self.logic.state.is_paused()),
                "isGame" => b(self.logic.state.is_game()),
                "isEditor" => b(self.logic.state.is_editor()),
                "isCampaign" => b(self.logic.state.is_campaign()),
                "hasSector" => b(self.logic.state.has_sector()),
                "hasSpawns" => b(self.logic.state.has_spawns()),
                "getState" => object(GameStateValue(self.logic.state.get_state())),
                "is" => match args {
                    [HostValue::Object(GameStateValue(value))] => b(self.logic.state.is(*value)),
                    [HostValue::Null] => b(false),
                    _ => return Err(error("GameState.is expects a GameState.State")),
                },
                "getSector" => {
                    if !args.is_empty() {
                        return Err(error("GameState.getSector expects no arguments"));
                    }
                    self.sector_key_value(self.logic.state.get_sector())
                }
                _ => return Err(missing(receiver, name)),
            }),
            Net => Ok(match name {
                "active" => b(self.services.net.active()),
                "client" => b(self.services.net.client()),
                "server" => b(self.services.net.server()),
                _ => return Err(missing(receiver, name)),
            }),
            Settings => self.settings_call(name, args),
            Bundle => {
                let key = string(argument(args, 0)?)?;
                match name {
                    "get" => self
                        .services
                        .bundle
                        .get(key)
                        .map(s)
                        .ok_or_else(|| error(format!("Missing bundle key '{key}'"))),
                    "has" => Ok(b(self.services.bundle.get(key).is_some())),
                    _ => Err(missing(receiver, name)),
                }
            }
            Content(_)
            | ContentLoader
            | ContentType(_)
            | BlockMeta(_)
            | BlockRequirement(_)
            | BlockRequirements(_)
            | ContentSequence(_)
            | ContentTechNodes(_)
            | ContentSet { .. }
            | TechNode(_)
            | TechNodes { .. }
            | ItemStackClass
            | ItemStack(_)
            | ItemStackArray(_)
            | ItemStackList(_) => self.content_call(receiver, name, args),
            _ => Err(missing(receiver, name)),
        }
    }
}

impl CanonicalRuntime<'_> {
    /// Rules stores the original sector locator; Java sees the existing Sector
    /// allocation held by its owning Planet, including in saved/campaign state.
    pub(super) fn sector_key_value(&self, key: Option<crate::type_::SectorId>) -> HostValue {
        nullable(key, |key| {
            let planet = self.services.planets.iter()
                .find(|planet| planet.declaration_key().id == key.planet).unwrap();
            HostObject::EventField(super::console_event_objects::EventFieldObject::Sector(
                planet.sector_ref(key.id),
            ))
        })
    }

    fn building_string(&self, reference: &BuildingRef) -> String {
        let v = self.logic.building(reference);
        format!(
            "Building#{}[{},{}]:{}",
            v.id,
            v.tile_x(),
            v.tile_y(),
            v.block.declared_name()
        )
    }

    fn to_string(&mut self, receiver: &HostObject) -> Result<String, HostError> {
        use crate::arc::util::floating_decimal::float_to_java_string;
        use HostObject::*;
        Ok(match receiver {
            ResourcePart(part) => part.display_string(self),
            SoundsClass => "mindustry.gen.Sounds".to_owned(),
            Sound { .. } => return Err(error("Sound.toString requires canonical audio file metadata binding")),
            LogicGlobals(value) => value.display_string(self)?,
            Fi(value) => value.path_string(),
            FiClass => "arc.files.Fi".into(),
            FileType(value) => value.as_str().into(),
            FileTypeClass => "arc.Files$FileType".into(),
            ItemSeqIterator(value) => value.display_string(),
            Json(value) => value.display_string(),
            JsonWriter(value) => value.display_string(),
            StringWriter(value) => value.text(),
            JsonOutputType(value) => value.name().to_owned(),
            JsonValue(value) => string(&value.call("toString", &[])?)?.to_owned(),
            JsonValueType(value) => value.name().to_owned(),
            JsonReader(value) => value.display_string(),
            JsonValueIterator(value) => value.display_string(),
            JsonClass | JsonWriterClass | StringWriterClass | JsonOutputTypeClass
            | JsonValueClass | JsonValueTypeClass | JsonReaderClass => receiver.class_name().to_owned(),
            ItemSeq(value) => value.to_java_string(self)?,
            ItemSeqClass => "mindustry.type.ItemSeq".to_owned(),
            SchematicClass => "mindustry.game.Schematic".to_owned(),
            SchematicTileClass => "mindustry.game.Schematic$Stile".to_owned(),
            SchematicTile(value) => super::console_schematic_collections::tile_to_string(value),
            SchematicCollection(value) => value.to_string(", ", true),
            RuleCollection(value) => value.display_string(self, ", ", true)?,
            SectorChild(value) => value.display_string(self)?,
            RuleIterator(value) => value.identity_key(),
            RuleEntry(value) => value.text(self)?,
            RuleSequence(value) => value.text(self)?,
            BlockMeta(meta) => meta.display_string(),
            Content(_)
            | BlockRequirement(_)
            | BlockRequirements(_)
            | ItemStack(_)
            | ItemStackArray(_)
            | ItemStackList(_)
            | ContentSequence(_)
            | ContentTechNodes(_)
            | ContentSet { .. }
            | TechNodes { .. } => {
                let value = self.content_call(receiver, "toString", &[])?;
                string(&value)?.into()
            }
            EventField(value) => value.display_string(
                self.services.planets,
                self.services.presets,
                self.services.bundle,
            ),
            Event(event) => format!(
                "{}@{:x}",
                event.full_name().replace(".EventType.", ".EventType$"),
                event.allocation_id() as u32
            ),
            Bullet(reference) => format!("Bullet#{}", self.logic.bullet(reference).id),
            CommandPosition(reference) => {
                let value = reference.borrow();
                format!(
                    "({},{})",
                    float_to_java_string(value.x),
                    float_to_java_string(value.y)
                )
            }
            GameStateValue(value) => match value {
                crate::game::State::Paused => "paused",
                crate::game::State::Playing => "playing",
                crate::game::State::Menu => "menu",
            }
            .into(),
            Player(reference) => {
                format!("Player#{}", self.logic.players.resolve_handle(reference).id)
            }
            Unit(reference) => {
                let u = self.logic.unit(reference);
                format!(
                    "Unit#{}:{} ({}, {})",
                    u.id,
                    u.type_ref().declared_name(),
                    float_to_java_string(u.x),
                    float_to_java_string(u.y)
                )
            }
            Building(reference) => self.building_string(reference),
            Team(id) => crate::game::Team::get(*id as i32).name.clone(),
            TeamData(id) => format!(
                "TeamData{{cores={}, team={}}}",
                self.to_string(&TeamCores(*id))?,
                crate::game::Team::get(i32::from(*id))
            ),
            TeamCores(id) => {
                let names = self.logic.state.teams.cores(*id)
                    .iter()
                    .map(|core| self.building_string(core))
                    .collect::<Vec<_>>();
                format!("[{}]", names.join(", "))
            }
            Tile(reference) => {
                let tile = self.logic.world.resolve_tile(reference);
                let (entity, team) = match &tile.build {
                    Some(build) => {
                        let build = self.logic.building(build);
                        (
                            super::console_build_classes::build_class_name(
                                self.logic.world.resolve_block(&build.block),
                            )?,
                            build.team,
                        )
                    }
                    None => ("null", crate::game::team::DERELICT),
                };
                format!(
                    "{}:{}:{}[{},{}] entity={}:{}",
                    tile.floor.declared_name(),
                    tile.block.declared_name(),
                    tile.overlay.declared_name(),
                    tile.x,
                    tile.y,
                    entity,
                    crate::game::Team::get(team as i32).name
                )
            }
            Items(module) => {
                let entries = (0..module.length())
                    .filter_map(|id| {
                        let amount = module.get_id(id as ContentId);
                        (amount != 0)
                            .then(|| format!("{}:{amount}", self.logic.world.items[id].name))
                    })
                    .collect::<Vec<_>>();
                format!("ItemModule{{{}}}", entries.join(","))
            }
            ContentType(kind) => kind.name().into(),
            Trigger(trigger) => trigger.name().into(),
            Vars | Menus | Call | Core | Units | TimeClass | GameStateClass | StateClass
            | Groups | TeamClass | ContentTypeClass | ContentConstants(_)
            | TechTree | Events | TriggerClass | EventTypeClass | EventClass(_)
            | ItemStackClass => format!("class {}", receiver.class_name()),
            // Java Object.toString: class name and this object's runtime-specific
            // identity hash, never a formatted copy of its mutable fields.
            _ => {
                let identity = match receiver {
                    TechNode(node) => node.identity_hash() as u32,
                    FloorChange(event) => event.allocation_id() as u32,
                    OverlayChange(event) => event.allocation_id() as u32,
                    World => self.logic.world as *const crate::core::World as usize as u32,
                    State => self.logic.state as *const crate::game::GameState as usize as u32,
                    Teams => &self.logic.state.teams as *const crate::game::Teams as usize as u32,
                    Settings => {
                        self.services.settings as *const crate::arc::settings::Settings as usize
                            as u32
                    }
                    Net => self.services.net as *const crate::net::Net as usize as u32,
                    NetClient => self.services.net_client.as_deref().unwrap() as *const crate::core::net_client::NetClient as usize as u32,
                    NetServer => self.services.net_server as *const crate::core::net_server::NetServer as usize as u32,
                    Ui => self.services.schematic_errors.as_deref().unwrap() as *const crate::ui::notifications::ErrorMessage as usize as u32,
                    Bundle => {
                        self.services.bundle as *const crate::ui::bundle::Bundle as usize as u32
                    }
                    ContentLoader => {
                        self.services.registry as *const crate::content::ContentRegistry as usize
                            as u32
                    }
                    UnitGroup => self.logic.units.unit_group.allocation_id() as u32,
                    UnitStatusBits(reference) => status_bits_hash(self.logic.unit(reference)),
                    PlayerGroup => self.logic.players.player_group.allocation_id() as u32,
                    Application => &self.logic.world.app_tasks as *const _ as usize as u32,
                    Input => 0x494e5055,
                    _ => unreachable!(),
                };
                format!(
                    "{}@{identity:x}",
                    receiver
                        .class_name()
                        .replace(".EventType.", ".EventType$")
                        .replace(".TechTree.", ".TechTree$")
                )
            }
        })
    }
    fn player_call(
        &mut self,
        reference: &EntityHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let p = self.logic.players.resolve_handle(reference);
        Ok(match name {
            "unit" if args.is_empty() => nullable(p.unit.clone(), HostObject::Unit),
            "team" if args.is_empty() => object(HostObject::Team(p.team)),
            "team" => {
                let id = team(argument(args, 0)?)?;
                let unit = p.unit.clone();
                self.logic.players.resolve_handle_mut(reference).team = id;
                if let Some(unit) = unit {
                    self.logic.unit_mut(&unit).team = id;
                }
                HostValue::Undefined
            }
            "core" => nullable(
                p.core(&self.logic.state, &self.logic.world, &self.logic.units)
                    .map(|v| v.object_ref()),
                HostObject::Building,
            ),
            "dead" => b(p
                .unit
                .as_ref()
                .is_none_or(|reference| !self.logic.unit(reference).is_valid())),
            "isLocal" => b(p.local),
            "isAdded" => b(p.added),
            "set" => {
                let x = num(args, 0)?;
                let y = num(args, 1)?;
                let p = self.logic.players.resolve_handle_mut(reference);
                p.x = x;
                p.y = y;
                HostValue::Undefined
            }
            _ => return Err(missing(&HostObject::Player(reference.clone()), name)),
        })
    }
    fn unit_call(
        &mut self,
        reference: &UnitRef,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let u = self.logic.unit(reference);
        Ok(match name {
            "isValid" => b(u.is_valid()),
            "isAdded" => b(u.added),
            "isFlying" => b(u.is_flying()),
            "isGrounded" => b(u.is_grounded()),
            "isPlayer" => b(u.is_player()),
            "isAI" => b(u.is_ai()),
            "isBoss" if args.is_empty() => {
                let boss = self.services.registry.status_builtin_reference(crate::content::StatusEffects::BOSS);
                b(u.is_boss(&boss))
            }
            "statusBits" if args.is_empty() => object(HostObject::UnitStatusBits(reference.clone())),
            "getDuration" => n(u.get_duration(status_arg(args)?)),
            "hasEffect" => b(u.has_effect(status_arg(args)?)),
            "isImmune" => b(self.logic.units.resolve_unit_type(u.type_ref()).immunities.contains(status_arg(args)?)),
            "sense" => {
                // UnitComp.sense(Content) reports seconds only for an applied bit.
                let effect = status_arg(args)?;
                n(if u.has_effect(effect) { u.get_duration(effect) / 60.0 } else { 0.0 })
            }
            "dst2" => {
                let dx = u.x - num(args, 0)?;
                let dy = u.y - num(args, 1)?;
                n(dx * dx + dy * dy)
            }
            "within" => {
                let dx = u.x - num(args, 0)?;
                let dy = u.y - num(args, 1)?;
                let r = num(args, 2)?;
                b(dx * dx + dy * dy < r * r)
            }
            "set" => {
                let x = num(args, 0)?;
                let y = num(args, 1)?;
                let u = self.logic.unit_mut(reference);
                u.x = x;
                u.y = y;
                HostValue::Undefined
            }
            "heal" => {
                let amount = if args.is_empty() {
                    u.max_health
                } else {
                    num(args, 0)?
                };
                self.logic.unit_mut(reference).heal(amount);
                HostValue::Undefined
            }
            "healFract" => {
                let amount = u.max_health * num(args, 0)?;
                self.logic.unit_mut(reference).heal(amount);
                HostValue::Undefined
            }
            _ => return Err(missing(&HostObject::Unit(reference.clone()), name)),
        })
    }
    fn building_call(
        &mut self,
        reference: &BuildingRef,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let v = self.logic.building(reference);
        Ok(match name {
            "healthf" => n(v.healthf()),
            "damaged" => b(v.damaged()),
            "isValid" => b(self.logic.world.building_is_valid(v)),
            "isAdded" => b(v.added),
            "pos" => n(v.tile),
            "tileX" => n(v.tile_x()),
            "tileY" => n(v.tile_y()),
            "heal" => {
                let amount = if args.is_empty() {
                    v.max_health
                } else {
                    num(args, 0)?
                };
                self.logic.building_mut(reference).heal(amount);
                HostValue::Undefined
            }
            _ => return Err(missing(&HostObject::Building(reference.clone()), name)),
        })
    }
    fn tile_call(
        &mut self,
        reference: &TileRef,
        name: &str,
        _args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let v = self.logic.world.resolve_tile(reference);
        Ok(match name {
            "pos" => n(reference.pos()),
            "worldx" => n(reference.x() as f32 * crate::world::TILE_SIZE),
            "worldy" => n(reference.y() as f32 * crate::world::TILE_SIZE),
            "block" => object(HostObject::Content(ContentValue::Block(v.block.clone()))),
            "floor" => object(HostObject::Content(ContentValue::Block(v.floor.clone()))),
            "overlay" => object(HostObject::Content(ContentValue::Block(v.overlay.clone()))),
            "team" => object(HostObject::Team(
                v.build
                    .as_ref()
                    .map_or(crate::game::team::DERELICT, |r| self.logic.building(r).team),
            )),
            _ => return Err(missing(&HostObject::Tile(reference.clone()), name)),
        })
    }
    fn team_call(
        &mut self,
        id: TeamId,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let t = Team::get(id as i32);
        Ok(match name {
            "localized" if args.is_empty() => s(t.localized(self.services.bundle)),
            "coloredName" if args.is_empty() => s(t.colored_name(t.localized(self.services.bundle))),
            "data" if args.is_empty() => object(HostObject::TeamData(id)),
            "isAlive" if args.is_empty() => b(t.is_alive(&self.logic.state.teams)),
            "core" => nullable(
                t.core(
                    &self.logic.state.teams,
                    &self.logic.world,
                    &self.logic.units,
                )
                .map(|v| v.object_ref()),
                HostObject::Building,
            ),
            "cores" => object(HostObject::TeamCores(id)),
            "items" => {
                let empty = ItemModule::canonical_empty(self.logic.world.item_count);
                object(HostObject::Items(
                    t.items(
                        &self.logic.state.teams,
                        &self.logic.world,
                        &empty,
                        &self.logic.units,
                    )
                    .share(),
                ))
            }
            "active" => b(t.active(&self.logic.state.teams, &self.logic.state.rules.borrow())),
            _ => return Err(missing(&HostObject::Team(id), name)),
        })
    }
    fn items_call(
        &mut self,
        module: &ItemModule,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let mut module = module.share();
        Ok(match name {
            "get" => n(module.get(&self.item_reference(argument(args, 0)?, module.length())?)),
            "set" => {
                module.set(
                    &self.item_reference(argument(args, 0)?, module.length())?,
                    num(args, 1)? as i32,
                );
                HostValue::Undefined
            }
            "add" => {
                module.add(
                    &self.item_reference(argument(args, 0)?, module.length())?,
                    num(args, 1)? as i32,
                );
                HostValue::Undefined
            }
            "remove" => {
                module.remove(
                    &self.item_reference(argument(args, 0)?, module.length())?,
                    num(args, 1)? as i32,
                );
                HostValue::Undefined
            }
            "clear" => {
                module.clear();
                HostValue::Undefined
            }
            "total" => n(module.total()),
            "any" => b(module.any()),
            "empty" => b(module.empty()),
            "has" => b(if args.len() == 1 {
                module.has(&self.item_reference(argument(args, 0)?, module.length())?)
            } else {
                module.has_amount(
                    &self.item_reference(argument(args, 0)?, module.length())?,
                    num(args, 1)? as i32,
                )
            }),
            "first" => self.item_value(module.first(&self.logic.world.items)),
            "take" => self.item_value(module.take(&self.logic.world.items)),
            _ => return Err(missing(&HostObject::Items(module), name)),
        })
    }
    fn item_reference(&self, value: &HostValue, length: usize) -> Result<ContentRef, HostError> {
        let (id, reference) = match value {
            HostValue::Object(HostObject::Content(ContentValue::Item(reference))) => {
                (self.logic.world.items.resolve(reference).id() as i32, Some(reference))
            }
            HostValue::Number(value) => (*value as i32, None),
            _ => return Err(error("Expected Item or item index")),
        };
        if id < 0 || id as usize >= length {
            return Err(error(format!("ArrayIndexOutOfBoundsException: {id}")));
        }
        Ok(match reference {
            Some(reference) => reference.clone(),
            None => self.logic.world.items.current_ref(id as ContentId),
        })
    }
    fn item_value(&self, reference: Option<ContentRef>) -> HostValue {
        nullable(reference.map(ContentValue::Item), HostObject::Content)
    }
    fn units_call(&mut self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match name {
            "__closestCandidates" => {
                let target = match argument(args, 0)? {
                    HostValue::Null => None,
                    v => Some(team(v)?),
                };
                let x = num(args, 1)?;
                let y = num(args, 2)?;
                let range = num(args, 3)?;
                if target == Some(crate::game::team::DERELICT) {
                    return Ok(HostValue::Array(Vec::new()));
                }
                let rectangle = crate::arc::math::geom::Rect::new(
                    x - range,
                    y - range,
                    range * 2.0,
                    range * 2.0,
                );
                // Preserve Teams.present and each TeamData QuadTree traversal order.
                let values = self
                    .logic
                    .state
                    .teams
                    .present
                    .iter()
                    .copied()
                    .filter(|id| Some(*id) != target)
                    .flat_map(|id| {
                        self.logic
                            .units
                            .units_in_rect(&self.logic.world, Some(id), rectangle)
                    })
                    .map(HostObject::Unit)
                    .map(object)
                    .collect();
                Ok(HostValue::Array(values))
            }
            "__targetable" | "__inFogTo" => {
                let HostValue::Object(HostObject::Unit(reference)) = argument(args, 0)? else {
                    return Err(error("Expected Unit"));
                };
                let target = match argument(args, 1)? {
                    HostValue::Null => None,
                    v => Some(team(v)?),
                };
                let u = self.logic.unit(reference);
                if name == "__targetable" {
                    // UnitType.targetable does not inspect the targeter, including Java null.
                    return Ok(b(self
                        .logic
                        .units
                        .resolve_unit_type(u.type_ref())
                        .targetable(u.has_payload())));
                }
                if target == Some(u.team) || !self.logic.state.rules.borrow().fog {
                    return Ok(b(false));
                }
                let visible = |x, y| {
                    self.logic.fog.is_visible(
                        target,
                        x,
                        y,
                        &self.logic.state.rules.borrow(),
                        self.logic.state.is_campaign(),
                    )
                };
                if u.hit_size <= 16.0 {
                    return Ok(b(!visible(u.x, u.y)));
                }
                let offset = u.hit_size / 2.0;
                Ok(b(![
                    (1, 0),
                    (1, 1),
                    (0, 1),
                    (-1, 1),
                    (-1, 0),
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                ]
                .iter()
                .any(|&(x, y)| {
                    visible(u.x + x as f32 * offset, u.y + y as f32 * offset)
                })))
            }
            _ => Err(missing(&HostObject::Units, name)),
        }
    }
    fn group_call(
        &mut self,
        receiver: &HostObject,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match receiver {
            HostObject::UnitGroup => {
                let group = &self.logic.units.unit_group;
                Ok(match name {
                    "size" => n(group.size() as u32),
                    "index" => object(HostObject::Unit(
                        group.index(group_index(args, group.size())?),
                    )),
                    "getByID" => nullable(
                        group.get_by_id(num(args, 0)? as crate::EntityId),
                        HostObject::Unit,
                    ),
                    "__references" => HostValue::Array(
                        group
                            .copy()
                            .into_iter()
                            .map(HostObject::Unit)
                            .map(object)
                            .collect(),
                    ),
                    "__eachBegin" => {
                        group.begin_update();
                        HostValue::Undefined
                    }
                    "__eachNext" => nullable(group.next_update(), HostObject::Unit),
                    "__eachCurrent" => object(HostObject::Unit(
                        group.current_update().ok_or_else(|| {
                            error("ArrayIndexOutOfBoundsException: EntityGroup iteration cursor")
                        })?,
                    )),
                    _ => return Err(missing(receiver, name)),
                })
            }
            HostObject::PlayerGroup => {
                let group = &self.logic.players.player_group;
                Ok(match name {
                    "size" => n(group.size() as u32),
                    "index" => object(HostObject::Player(
                        group.index(group_index(args, group.size())?),
                    )),
                    "getByID" => nullable(
                        group.get_by_id(num(args, 0)? as crate::EntityId),
                        HostObject::Player,
                    ),
                    "__references" => HostValue::Array(
                        group
                            .handles()
                            .into_iter()
                            .map(HostObject::Player)
                            .map(object)
                            .collect(),
                    ),
                    "__eachBegin" => {
                        group.begin_update();
                        HostValue::Undefined
                    }
                    "__eachNext" => nullable(group.next_update(), HostObject::Player),
                    "__eachCurrent" => object(HostObject::Player(
                        group.current_update().ok_or_else(|| {
                            error("ArrayIndexOutOfBoundsException: EntityGroup iteration cursor")
                        })?,
                    )),
                    _ => return Err(missing(receiver, name)),
                })
            }
            _ => unreachable!(),
        }
    }
    fn ui_call(&mut self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        let announcements = self.services.announcements.as_ref()
            .ok_or_else(|| error("NullPointerException: Vars.ui"))?;
        let text = self.services.announcement_text.unwrap();
        match (name, args) {
            ("showInfo" | "showErrorMessage", [message]) => {
                self.services.schematic_errors.as_deref_mut().unwrap()
                    .show(string(message)?.into(), name == "showInfo");
            }
            ("showText", [title, message] | [title, message, _]) => {
                let align = if args.len() == 3 { number(&args[2])? as i32 } else { crate::graphics::draw::align::CENTER };
                self.services.schematic_errors.as_deref_mut().unwrap()
                    .show_text(string(title)?, string(message)?, align);
            }
            ("hasAnnouncement", []) => return Ok(b(announcements.has_announcement())),
            ("announce", [message]) => announcements.announce(string(message)?.into(), 3.0, text),
            ("announce", [message, duration]) => announcements.announce(string(message)?.into(), number(duration)? as f32, text),
            ("showInfoToast", [message, duration]) => announcements.show_info_toast(
                string(message)?.into(), number(duration)? as f32, self.logic.state.is_menu(), text,
            ),
            ("showInfoPopup", [message, id, duration, align, top, left, bottom, right]) => {
                let message = match message { HostValue::Null => None, v => Some(string(v)?.to_owned()) };
                let id = match id { HostValue::Null => None, v => Some(string(v)?.encode_utf16().collect()) };
                announcements.show_info_popup(
                    message, id, number(duration)? as f32, number(align)? as i32,
                    [number(top)? as i32, number(left)? as i32, number(bottom)? as i32, number(right)? as i32], text,
                );
            }
            _ => return Err(missing(&HostObject::Ui, name)),
        }
        Ok(HostValue::Undefined)
    }
    fn settings_call(&mut self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        use crate::arc::settings::SettingValue;
        let key = string(argument(args, 0)?)?;
        Ok(match name {
            "getBool" => b(if args.len() > 1 {
                self.services
                    .settings
                    .get_bool_or(key, boolean(argument(args, 1)?)?)
            } else {
                self.services.settings.get_bool(key)
            }),
            "getInt" => n(if args.len() > 1 {
                self.services.settings.get_int_or(key, num(args, 1)? as i32)
            } else {
                self.services.settings.get_int(key)
            }),
            "getFloat" => n(if args.len() > 1 {
                self.services.settings.get_float_or(key, num(args, 1)?)
            } else {
                self.services.settings.get_float(key)
            }),
            "getString" => {
                if args.len() > 1 {
                    s(self
                        .services
                        .settings
                        .get_string_or(key, string(argument(args, 1)?)?))
                } else {
                    self.services
                        .settings
                        .get_string(key)
                        .map_or(HostValue::Null, s)
                }
            }
            "put" => {
                let value = match argument(args, 1)? {
                    HostValue::Bool(v) => SettingValue::Bool(*v),
                    HostValue::String(v) => SettingValue::String(v.clone()),
                    HostValue::Number(v)
                        if v.fract() == 0.0 && *v >= i32::MIN as f64 && *v <= i32::MAX as f64 =>
                    {
                        SettingValue::Int(*v as i32)
                    }
                    HostValue::Number(v) => SettingValue::Float(*v as f32),
                    _ => return Err(error("Settings.put expects boolean, number or string")),
                };
                self.services.settings.put(key, value);
                HostValue::Undefined
            }
            "remove" => {
                self.services.settings.remove(key);
                HostValue::Undefined
            }
            _ => return Err(missing(&HostObject::Settings, name)),
        })
    }
}

fn group_index(args: &[HostValue], size: usize) -> Result<usize, HostError> {
    let index = num(args, 0)? as i32;
    if index < 0 || index as usize >= size {
        return Err(error(format!(
            "IndexOutOfBoundsException: {index}, size: {size}"
        )));
    }
    Ok(index as usize)
}
