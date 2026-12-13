// Source: core/src/mindustry/game/EventType.java
//! Shared native event bodies and their real typed SimulationEventBus listeners.
//! A clone below retains the same event allocation; fields are read only during
//! one property operation. Native listener weak handles do not prolong callbacks.
use super::{
    console_event_host::{CallbackLease, EventRuntime},
    console_host::{HostObject, argument, error, object},
    script_host::{HostError, HostValue},
};
use crate::{
    arc::events::{EventListener, WeakEventListener},
    core::simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents},
    game::event_type::*,
};

fn string_value(value: &HostValue) -> Result<String, HostError> {
    match value {
        HostValue::String(value) => Ok(value.clone()),
        _ => Err(error("Expected String")),
    }
}
fn bool_value(value: &HostValue) -> Result<bool, HostError> {
    match value {
        HostValue::Bool(value) => Ok(*value),
        _ => Err(error("Expected boolean")),
    }
}
fn int_value(value: &HostValue) -> Result<i32, HostError> {
    match value {
        HostValue::Number(value) => Ok(*value as i32),
        _ => Err(error("Expected int")),
    }
}
fn number_value(value: i32) -> HostValue {
    HostValue::Number(value as f64)
}
fn arity(args: &[HostValue], expected: usize) -> Result<(), HostError> {
    if args.len() == expected {
        Ok(())
    } else {
        Err(error(format!(
            "Constructor expects {expected} arguments, got {}",
            args.len()
        )))
    }
}
fn optional_value<T>(value: Option<T>, convert: impl FnOnce(T) -> HostValue) -> HostValue {
    value.map_or(HostValue::Null, convert)
}
fn optional_arg<T>(
    value: &HostValue,
    convert: impl FnOnce(&HostValue) -> Result<T, HostError>,
) -> Result<Option<T>, HostError> {
    if matches!(value, HostValue::Null) {
        Ok(None)
    } else {
        convert(value).map(Some)
    }
}
pub(super) fn config_value(value: &crate::io::type_io::Object) -> Result<HostValue, HostError> {
    use crate::{ctype::ContentValue, io::type_io::Object};
    Ok(match value {
        Object::Null => HostValue::Null,
        Object::Integer(v) => HostValue::Number(*v as f64),
        Object::Long(v) => HostValue::Number(*v as f64),
        Object::Float(v) => HostValue::Number(*v as f64),
        Object::Double(v) => HostValue::Number(*v),
        Object::Boolean(v) => HostValue::Bool(*v),
        Object::String(v) => HostValue::String(v.clone()),
        Object::Block(v) => object(HostObject::Content(ContentValue::Block(v.clone()))),
        Object::UnitType(v) => object(HostObject::Content(ContentValue::Unit(v.clone()))),
        Object::Weather(v) => object(HostObject::Content(ContentValue::Weather(v.clone()))),
        Object::TeamEntry(v) => object(HostObject::Content(ContentValue::TeamEntry(v.clone()))),
        Object::Item(v) => object(HostObject::Content(ContentValue::Item(v.clone()))),
        Object::Liquid(v) => object(HostObject::Content(ContentValue::Liquid(v.clone()))),
        Object::Status(v) => object(HostObject::Content(ContentValue::Status(v.clone()))),
        Object::Building(v) => object(HostObject::Building(v.clone())),
        Object::Unit(v) => object(HostObject::Unit(v.clone())),
        Object::UnitBox(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::UnitBox(v.clone()),
        )),
        Object::TechNode(v) => object(HostObject::TechNode(v.clone())),
        Object::Team(v) => object(HostObject::Team(*v)),
        Object::StringUtf16(_) => {
            return Err(error(
                "Unpaired UTF-16 configuration strings require the native UTF-16 value binding",
            ));
        }
        Object::Content(_, _) | Object::LAccess(_) | Object::UnitCommand(_) => {
            return Err(error(
                "Configuration ID must be bound to its original native object before scripting",
            ));
        }
        Object::IntSeq(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::IntSeq(v.clone()),
        )),
        Object::Point2(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::Point2(v.clone()),
        )),
        Object::Point2Array(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::Point2Array(v.clone()),
        )),
        Object::Bytes(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::Bytes(v.clone()),
        )),
        Object::Booleans(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::Booleans(v.clone()),
        )),
        Object::Vec2Array(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::Vec2Array(v.clone()),
        )),
        Object::Vec2(v) => event_field(EventFieldObject::Configuration(ConfigurationObject::Vec2(
            v.clone(),
        ))),
        Object::Ints(v) => event_field(EventFieldObject::Configuration(ConfigurationObject::Ints(
            v.clone(),
        ))),
        Object::Objects(v) => event_field(EventFieldObject::Configuration(
            ConfigurationObject::Objects(v.clone()),
        )),
    })
}
pub(super) fn config_arg(value: &HostValue) -> Result<crate::io::type_io::Object, HostError> {
    use crate::{ctype::ContentValue, io::type_io::Object};
    Ok(match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::Configuration(value))) => {
            value.to_object()
        }
        HostValue::Null => Object::Null,
        HostValue::Bool(v) => Object::Boolean(*v),
        HostValue::String(v) => Object::String(v.clone()),
        HostValue::Number(v)
            if v.fract() == 0.0 && *v >= i32::MIN as f64 && *v <= i32::MAX as f64 =>
        {
            Object::Integer(*v as i32)
        }
        HostValue::Number(v) => Object::Double(*v),
        HostValue::Object(HostObject::Content(content)) => match content {
            ContentValue::Block(v) => Object::Block(v.clone()),
            ContentValue::Unit(v) => Object::UnitType(v.clone()),
            ContentValue::Weather(v) => Object::Weather(v.clone()),
            ContentValue::TeamEntry(v) => Object::TeamEntry(v.clone()),
            ContentValue::Item(v) => Object::Item(v.clone()),
            ContentValue::Liquid(v) => Object::Liquid(v.clone()),
            ContentValue::Status(v) => Object::Status(v.clone()),
            ContentValue::Other(_) => return Err(error("Expected a canonical content object")),
        },
        HostValue::Object(HostObject::Building(v)) => Object::Building(v.clone()),
        HostValue::Object(HostObject::Unit(v)) => Object::Unit(v.clone()),
        HostValue::Object(HostObject::TechNode(v)) => Object::TechNode(v.clone()),
        HostValue::Object(HostObject::Team(v)) => Object::Team(*v),
        _ => return Err(error("Expected a native configuration value")),
    })
}
macro_rules! receiver_argument {
    ($name:ident,$variant:ident,$ty:ty) => {
        fn $name(value: &HostValue) -> Result<$ty, HostError> {
            match value {
                HostValue::Object(HostObject::$variant(value)) => Ok(value.clone()),
                _ => Err(error(concat!("Expected ", stringify!($variant)))),
            }
        }
    };
}
receiver_argument!(team_arg, Team, crate::TeamId);
receiver_argument!(unit_arg, Unit, crate::entities::UnitRef);
receiver_argument!(building_arg, Building, crate::world::BuildingRef);
receiver_argument!(tile_arg, Tile, crate::world::TileRef);
receiver_argument!(
    player_arg,
    Player,
    crate::entities::entity_pool::EntityHandle
);
receiver_argument!(
    bullet_arg,
    Bullet,
    crate::entities::entity_pool::EntityHandle
);
receiver_argument!(content_arg, Content, crate::ctype::ContentValue);
fn item_arg(value: &HostValue) -> Result<crate::ctype::ContentRef, HostError> {
    match value {
        HostValue::Object(HostObject::Content(crate::ctype::ContentValue::Item(item))) => {
            Ok(item.clone())
        }
        _ => Err(error("Expected Item")),
    }
}
receiver_argument!(item_stack_arg, ItemStack, crate::type_::ItemStackRef);
receiver_argument!(
    position_arg,
    CommandPosition,
    crate::world::command_building::CommandPositionRef
);
receiver_argument!(state_arg, GameStateValue, crate::game::State);

#[derive(Clone, Debug)]
pub enum EventFieldObject {
    Configuration(ConfigurationObject),
    MultiPacker(crate::graphics::multi_packer::MultiPackerRef),
    NetConnection(crate::net::net_connection::NetConnectionRef),
    ConnectPacket(crate::net::packets::ConnectPacketRef),
    GamemodeClass,
    Gamemode(crate::game::Gamemode),
    Sector(crate::type_::SectorRef),
    AssetSeq(crate::modding::data::AssetSeq),
    Asset(crate::modding::data::AssetRef),
    DataAssetTypeClass,
    DataAssetType(crate::modding::data::DataAssetType),
    Rules(crate::game::RulesRef),
    Host(crate::net::host::HostRef),
    Schematic(crate::game::SchematicHandle),
    AdminActionClass,
    AdminAction(crate::net::packets::AdminAction),
    MenuResultClass,
    MenuResult(crate::ui::menu_builder::MenuResult),
    MenuValues(crate::ui::menu_builder::MenuResultValues),
}
fn multi_packer_arg(
    value: &HostValue,
) -> Result<crate::graphics::multi_packer::MultiPackerRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::MultiPacker(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected MultiPacker")),
    }
}
fn net_connection_arg(
    value: &HostValue,
) -> Result<crate::net::net_connection::NetConnectionRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::NetConnection(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected NetConnection")),
    }
}
fn connect_packet_arg(
    value: &HostValue,
) -> Result<crate::net::packets::ConnectPacketRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::ConnectPacket(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected ConnectPacket")),
    }
}
fn event_field(value: EventFieldObject) -> HostValue {
    object(HostObject::EventField(value))
}
fn sector_arg(value: &HostValue) -> Result<crate::type_::SectorRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::Sector(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected Sector")),
    }
}
fn asset_seq_arg(value: &HostValue) -> Result<crate::modding::data::AssetSeq, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::AssetSeq(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected Seq<DataAsset>")),
    }
}
fn asset_arg(value: &HostValue) -> Result<crate::modding::data::AssetRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::Asset(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected DataAsset")),
    }
}
fn asset_seq_index(value: &HostValue, size: usize) -> Result<usize, HostError> {
    let index = int_value(value)?;
    if index < 0 || index as usize >= size {
        return Err(error(format!(
            "Seq index {index} out of bounds for size {size}"
        )));
    }
    Ok(index as usize)
}
fn rules_arg(value: &HostValue) -> Result<crate::game::RulesRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::Rules(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected Rules")),
    }
}
fn host_arg(value: &HostValue) -> Result<crate::net::host::HostRef, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::Host(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected Host")),
    }
}
fn schematic_arg(value: &HostValue) -> Result<crate::game::SchematicHandle, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::Schematic(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected Schematic")),
    }
}
fn admin_action_arg(value: &HostValue) -> Result<crate::net::packets::AdminAction, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::AdminAction(value))) => {
            Ok(*value)
        }
        _ => Err(error("Expected AdminAction")),
    }
}
fn menu_result_arg(value: &HostValue) -> Result<crate::ui::menu_builder::MenuResult, HostError> {
    match value {
        HostValue::Object(HostObject::EventField(EventFieldObject::MenuResult(value))) => {
            Ok(value.clone())
        }
        _ => Err(error("Expected MenuResult")),
    }
}
fn menu_value(value: crate::ui::menu_builder::MenuValue) -> HostValue {
    use crate::ui::menu_builder::MenuValue;
    match value {
        MenuValue::Float(value) => HostValue::Number(value as f64),
        MenuValue::Bool(value) => HostValue::Bool(value),
        MenuValue::String(value) => HostValue::String(value),
    }
}
fn menu_arg(value: &HostValue) -> Result<crate::ui::menu_builder::MenuValue, HostError> {
    use crate::ui::menu_builder::MenuValue;
    match value {
        HostValue::Bool(value) => Ok(MenuValue::Bool(*value)),
        HostValue::String(value) => Ok(MenuValue::String(value.clone())),
        _ => Err(error(
            "Menu values currently bind String and Boolean assignments; native Java numeric wrapper identities remain unported",
        )),
    }
}
fn float_arg(value: &HostValue) -> Result<f32, HostError> {
    match value {
        HostValue::Number(value) => Ok(*value as f32),
        _ => Err(error("Expected float")),
    }
}
fn long_arg(value: &HostValue) -> Result<i64, HostError> {
    match value {
        HostValue::Number(value) => Ok(*value as i64),
        _ => Err(error("Expected long")),
    }
}
fn admin_action_name(value: crate::net::packets::AdminAction) -> &'static str {
    use crate::net::packets::AdminAction;
    match value {
        AdminAction::Kick => "kick",
        AdminAction::Ban => "ban",
        AdminAction::Trace => "trace",
        AdminAction::Wave => "wave",
        AdminAction::SwitchTeam => "switchTeam",
    }
}
impl EventFieldObject {
    pub fn identity_key(&self) -> String {
        match self {
            Self::Configuration(value) => {
                format!("config:{}:{}", value.class_name(), value.allocation_id())
            }
            Self::MultiPacker(value) => format!("multipacker:{}", value.allocation_id()),
            Self::NetConnection(value) => format!("netconnection:{}", value.allocation_id()),
            Self::ConnectPacket(value) => format!("connectpacket:{}", value.allocation_id()),
            Self::GamemodeClass => "class:mindustry.game.Gamemode".into(),
            Self::Gamemode(value) => format!("gamemode:{}", *value as u8),
            Self::Sector(value) => format!("sector:{}", value.allocation_id()),
            Self::AssetSeq(value) => format!("assetseq:{}", value.allocation_id()),
            Self::Asset(value) => format!("dataasset:{}", value.allocation_id()),
            Self::DataAssetTypeClass => "class:mindustry.mod.data.DataAssetType".into(),
            Self::DataAssetType(value) => format!("dataassettype:{}", *value as u8),
            Self::Rules(value) => format!("rules:{}", value.allocation_id()),
            Self::Host(value) => format!("host:{}", value.allocation_id()),
            Self::Schematic(value) => format!("schematic:{}", std::rc::Rc::as_ptr(value) as usize),
            Self::AdminActionClass => "class:mindustry.net.Packets.AdminAction".into(),
            Self::AdminAction(value) => format!("adminaction:{}", *value as u8),
            Self::MenuResultClass => "class:mindustry.ui.builder.MenuResult".into(),
            Self::MenuResult(value) => format!("menuresult:{}", value.allocation_id()),
            Self::MenuValues(value) => {
                format!("menuvalues:{}", std::rc::Rc::as_ptr(value) as usize)
            }
        }
    }
    pub fn class_name(&self) -> &'static str {
        match self {
            Self::Configuration(value) => value.class_name(),
            Self::MultiPacker(_) => "mindustry.graphics.MultiPacker",
            Self::NetConnection(_) => "mindustry.net.NetConnection",
            Self::ConnectPacket(_) => "mindustry.net.Packets.ConnectPacket",
            Self::GamemodeClass | Self::Gamemode(_) => "mindustry.game.Gamemode",
            Self::Sector(_) => "mindustry.type.Sector",
            Self::AssetSeq(_) => "arc.struct.Seq",
            Self::Asset(value) => {
                use crate::modding::data::Asset;
                match &*value.borrow() {
                    Asset::Patch(_) => "mindustry.mod.data.PatchAsset",
                    Asset::Content(_) => "mindustry.mod.data.ContentAsset",
                    Asset::Bundle(_) => "mindustry.mod.data.BundleAsset",
                    Asset::Image(_) => "mindustry.mod.data.ImageAsset",
                    Asset::Sound(_) => "mindustry.mod.data.SoundAsset",
                    Asset::Music(_) => "mindustry.mod.data.MusicAsset",
                }
            }
            Self::DataAssetTypeClass | Self::DataAssetType(_) => "mindustry.mod.data.DataAssetType",
            Self::Rules(_) => "mindustry.game.Rules",
            Self::Host(_) => "mindustry.net.Host",
            Self::Schematic(_) => "mindustry.game.Schematic",
            Self::AdminActionClass | Self::AdminAction(_) => "mindustry.net.Packets.AdminAction",
            Self::MenuResultClass | Self::MenuResult(_) => "mindustry.ui.builder.MenuResult",
            Self::MenuValues(_) => "arc.struct.ObjectMap",
        }
    }
    pub fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::Configuration(value) => value.fields(),
            Self::MultiPacker(_) => &[],
            Self::NetConnection(_) => NET_CONNECTION_FIELDS,
            Self::ConnectPacket(_) => CONNECT_PACKET_FIELDS,
            Self::GamemodeClass => &["survival", "sandbox", "attack", "pvp", "editor"],
            Self::Gamemode(_) => &["hidden"],
            Self::Sector(_) => &[
                "id", "threat", "generateEnemyBase", "info", "tile", "planet", "preset", "shieldTarget",
            ],
            Self::AssetSeq(_) => &["size"],
            Self::Asset(value) => {
                use crate::modding::data::Asset;
                match &*value.borrow() {
                    Asset::Patch(_) => &["path", "name", "stringHash", "patch", "error"],
                    Asset::Content(_) => &["path", "name", "stringHash", "data", "errored", "type"],
                    _ => &["path", "name", "stringHash"],
                }
            }
            Self::DataAssetTypeClass => &["patch", "content", "bundle", "image", "sound", "music"],
            Self::DataAssetType(_) => &["folder", "embedded"],
            Self::Rules(_) => RULES_FIELDS,
            Self::Host(_) => &[
                "name",
                "address",
                "mapname",
                "description",
                "wave",
                "players",
                "playerLimit",
                "version",
                "versionType",
                "mode",
                "modeName",
                "ping",
                "port",
            ],
            Self::Schematic(_) => &["width", "height", "tiles", "labels", "tags", "file"],
            Self::AdminActionClass => &["kick", "ban", "trace", "wave", "switchTeam"],
            Self::AdminAction(_) => &[],
            Self::MenuResultClass => &[
                "maxResultLen",
                "maxValueLen",
                "maxTotalStringLen",
                "maxTotalValues",
            ],
            Self::MenuResult(_) => &["token", "result", "values"],
            Self::MenuValues(_) => &["size"],
        }
    }
    pub fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::Configuration(value) => value.methods(),
            Self::MultiPacker(_) => &["has", "registerOutlined", "isOutlined", "dispose", "equals"],
            Self::NetConnection(_) | Self::ConnectPacket(_) => &["equals"],
            Self::GamemodeClass => &["values", "valueOf"],
            Self::Gamemode(_) => &["name", "ordinal", "apply"],
            Self::Sector(_) => &[
                "hasSave", "isNear", "near", "__nearSize", "__nearGet", "getLight", "equals", "displayThreat", "unlocked",
                "allowLaunchSchematics", "allowLaunchLoadout", "isShielded", "isAttacked",
                "hasBase", "isFrozen", "hasEnemyBase", "isBeingPlayed", "name", "setName",
                "isCaptured", "locked", "getSize", "saveInfo", "loadInfo", "clearInfo",
                "items", "addItems", "removeItems", "removeItem",
            ],
            Self::AssetSeq(_) => &[
                "get", "set", "add", "remove", "clear", "contains", "isEmpty", "any", "first",
                "peek", "reverse",
            ],
            Self::Asset(_) => &[
                "getType",
                "getFullPath",
                "setPath",
                "isAlwaysEmbedded",
                "equals",
            ],
            Self::DataAssetTypeClass => &["values", "valueOf"],
            Self::DataAssetType(_) => &["name", "ordinal", "create"],
            Self::Rules(_) => &[
                "mode",
                "hasEnv",
                "buildRadius",
                "unitBuildSpeed",
                "unitCost",
                "unitDamage",
                "unitHealth",
                "unitCrashDamage",
                "unitMineSpeed",
                "blockHealth",
                "blockDamage",
                "buildSpeed",
                "unitActivationDelay",
                "isInfiniteResources",
                "isBlockBanned",
                "isUnitBanned",
                "equals",
            ],
            Self::Host(_) => &["equals"],
            Self::Schematic(_) => &[
                "powerProduction", "powerConsumption", "requirements", "hasCore", "findCore",
                "save", "addSteamID", "removeSteamID", "createSteamFolder", "createSteamPreview",
                "name",
                "description",
                "getSteamID",
                "steamTitle",
                "steamDescription",
                "steamTag",
                "compareTo",
                "equals",
            ],
            Self::AdminActionClass => &["values", "valueOf"],
            Self::AdminAction(_) => &["name", "ordinal", "compareTo", "equals"],
            Self::MenuResultClass => &["<init>"],
            Self::MenuResult(_) => &[
                "wasCancelled",
                "is",
                "getString",
                "getFloat",
                "getBool",
                "equals",
            ],
            Self::MenuValues(_) => &[
                "get",
                "put",
                "remove",
                "clear",
                "containsKey",
                "isEmpty",
                "notEmpty",
            ],
        }
    }
    pub fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match self {
            Self::Configuration(value) => value.get(name),
            Self::MultiPacker(_) => Err(error(format!("MultiPacker has no field '{name}'"))),
            Self::NetConnection(value) => net_connection_get(&value.borrow(), name),
            Self::ConnectPacket(value) => connect_packet_get(&value.borrow(), name),
            Self::GamemodeClass => {
                let value = crate::game::Gamemode::ALL
                    .into_iter()
                    .find(|value| value.name() == name)
                    .ok_or_else(|| error(format!("Gamemode has no constant '{name}'")))?;
                Ok(event_field(Self::Gamemode(value)))
            }
            Self::Gamemode(value) => match name {
                "hidden" => Ok(HostValue::Bool(value.hidden())),
                _ => Err(error(format!("Gamemode has no field '{name}'"))),
            },
            Self::Sector(value) => {
                if name == "tile" {
                    return Ok(object(HostObject::SectorChild(super::console_sector_children::SectorChildObject::Tile(value.clone()))));
                }
                let value = value.borrow();
                Ok(match name {
                    "id" => number_value(value.key.id),
                    "threat" => HostValue::Number(value.threat as f64),
                    "generateEnemyBase" => HostValue::Bool(value.generate_enemy_base),
                    "info" => object(HostObject::SectorChild(
                        super::console_sector_children::SectorChildObject::Info(value.info.clone()),
                    )),
                    _ => return Err(error(format!("Sector has no field '{name}'"))),
                })
            }
            Self::AssetSeq(value) => match name {
                "size" => Ok(HostValue::Number(value.len() as f64)),
                _ => Err(error(format!("Seq has no field '{name}'"))),
            },
            Self::Asset(value) => {
                use crate::modding::data::Asset;
                let value = value.borrow();
                Ok(match name {
                    "path" => HostValue::String(value.base().path.clone()),
                    "name" => HostValue::String(value.base().name.clone()),
                    "stringHash" => {
                        optional_value(value.base().string_hash.clone(), HostValue::String)
                    }
                    "patch" => match &*value {
                        Asset::Patch(value) => HostValue::String(value.patch.clone()),
                        _ => return Err(error("Expected PatchAsset")),
                    },
                    "error" => match &*value {
                        Asset::Patch(value) => HostValue::Bool(value.error),
                        _ => return Err(error("Expected PatchAsset")),
                    },
                    "data" => match &*value {
                        Asset::Content(value) => HostValue::String(value.data.clone()),
                        _ => return Err(error("Expected ContentAsset")),
                    },
                    "errored" => match &*value {
                        Asset::Content(value) => HostValue::Bool(value.errored),
                        _ => return Err(error("Expected ContentAsset")),
                    },
                    "type" => match &*value {
                        Asset::Content(value) => {
                            object(HostObject::ContentType(value.content_type))
                        }
                        _ => return Err(error("Expected ContentAsset")),
                    },
                    _ => return Err(error(format!("DataAsset has no field '{name}'"))),
                })
            }
            Self::DataAssetTypeClass => {
                let value = crate::modding::data::DataAssetType::ALL
                    .into_iter()
                    .find(|value| value.name() == name)
                    .ok_or_else(|| error(format!("DataAssetType has no constant '{name}'")))?;
                Ok(event_field(Self::DataAssetType(value)))
            }
            Self::DataAssetType(value) => match name {
                "folder" => Ok(HostValue::String(value.folder().into())),
                "embedded" => Ok(HostValue::Bool(value.embedded())),
                _ => Err(error(format!("DataAssetType has no field '{name}'"))),
            },
            Self::Rules(value) => rules_get(&value.borrow(), name),
            Self::Host(value) => {
                let value = value.borrow();
                Ok(match name {
                    "name" => HostValue::String(value.name.clone()),
                    "address" => HostValue::String(value.address.clone()),
                    "mapname" => HostValue::String(value.map_name.clone()),
                    "description" => HostValue::String(value.description.clone()),
                    "wave" => number_value(value.wave),
                    "players" => number_value(value.players),
                    "playerLimit" => number_value(value.player_limit),
                    "version" => number_value(value.version),
                    "versionType" => HostValue::String(value.version_type.clone()),
                    "mode" => event_field(Self::Gamemode(value.mode)),
                    "modeName" => optional_value(value.mode_name.clone(), HostValue::String),
                    "ping" => number_value(value.ping),
                    "port" => number_value(value.port),
                    _ => return Err(error(format!("Host has no field '{name}'"))),
                })
            }
            Self::Schematic(value) => {
                let value = value.borrow();
                match name {
                    "width" => Ok(number_value(value.width)),
                    "height" => Ok(number_value(value.height)),
                    "file" => Ok(optional_value(value.file.clone(), |file| object(HostObject::Fi(file)))),
                    "tiles" => Ok(object(HostObject::SchematicCollection(super::console_schematic_collections::SchematicCollectionObject::Tiles(value.tiles.clone())))),
                    "labels" => Ok(object(HostObject::SchematicCollection(super::console_schematic_collections::SchematicCollectionObject::Labels(value.labels.clone())))),
                    "tags" => Ok(object(HostObject::RuleCollection(super::console_rule_children::RuleCollectionObject::Tags(value.tags.clone())))),
                    _ => Err(error(format!(
                        "{} has no field '{name}'",
                        self.class_name()
                    ))),
                }
            }
            Self::AdminActionClass => {
                let value = crate::net::packets::AdminAction::ALL
                    .into_iter()
                    .find(|value| admin_action_name(*value) == name)
                    .ok_or_else(|| error(format!("AdminAction has no constant '{name}'")))?;
                Ok(event_field(Self::AdminAction(value)))
            }
            Self::AdminAction(_) => Err(error(format!(
                "{} has no field '{name}'",
                self.class_name()
            ))),
            Self::MenuResultClass => {
                use crate::ui::menu_builder::MenuResult;
                Ok(HostValue::Number(match name {
                    "maxResultLen" => MenuResult::MAX_RESULT_LEN,
                    "maxValueLen" => MenuResult::MAX_VALUE_LEN,
                    "maxTotalStringLen" => MenuResult::MAX_TOTAL_STRING_LEN,
                    "maxTotalValues" => MenuResult::MAX_TOTAL_VALUES,
                    _ => return Err(error(format!("MenuResult has no constant '{name}'"))),
                } as f64))
            }
            Self::MenuResult(value) => {
                let value = value.borrow();
                Ok(match name {
                    "token" => HostValue::Number(value.token as f64),
                    "result" => optional_value(value.result.clone(), HostValue::String),
                    "values" => event_field(Self::MenuValues(value.values.clone())),
                    _ => return Err(error(format!("MenuResult has no field '{name}'"))),
                })
            }
            Self::MenuValues(value) => match name {
                "size" => Ok(HostValue::Number(value.borrow().len() as f64)),
                _ => Err(error(format!("ObjectMap has no field '{name}'"))),
            },
        }
    }
    pub fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match (self, name) {
            (Self::Configuration(body), name) => body.set(name, &value)?,
            (Self::NetConnection(connection), name) => {
                net_connection_set(&mut connection.borrow_mut(), name, &value)?
            }
            (Self::ConnectPacket(packet), name) => {
                connect_packet_set(&mut packet.borrow_mut(), name, &value)?
            }
            (Self::Sector(sector), "info") => {
                let HostValue::Object(HostObject::SectorChild(
                    super::console_sector_children::SectorChildObject::Info(info),
                )) = value else { return Err(error("Expected SectorInfo")); };
                sector.borrow_mut().info = info;
            }
            (Self::Sector(sector), "threat") => sector.borrow_mut().threat = float_arg(&value)?,
            (Self::Sector(sector), "generateEnemyBase") => {
                sector.borrow_mut().generate_enemy_base = bool_value(&value)?
            }
            (Self::Asset(asset), name) => {
                use crate::modding::data::Asset;
                let mut asset = asset.borrow_mut();
                match name {
                    "path" => asset.base_mut().path = string_value(&value)?,
                    "name" => asset.base_mut().name = string_value(&value)?,
                    "stringHash" => {
                        asset.base_mut().string_hash = optional_arg(&value, string_value)?
                    }
                    "patch" => match &mut *asset {
                        Asset::Patch(asset) => asset.patch = string_value(&value)?,
                        _ => return Err(error("Expected PatchAsset")),
                    },
                    "error" => match &mut *asset {
                        Asset::Patch(asset) => asset.error = bool_value(&value)?,
                        _ => return Err(error("Expected PatchAsset")),
                    },
                    "data" => match &mut *asset {
                        Asset::Content(asset) => asset.data = string_value(&value)?,
                        _ => return Err(error("Expected ContentAsset")),
                    },
                    "errored" => match &mut *asset {
                        Asset::Content(asset) => asset.errored = bool_value(&value)?,
                        _ => return Err(error("Expected ContentAsset")),
                    },
                    "type" => {
                        let HostValue::Object(HostObject::ContentType(ty)) = value else {
                            return Err(error("Expected ContentType"));
                        };
                        match &mut *asset {
                            Asset::Content(asset) => asset.content_type = ty,
                            _ => return Err(error("Expected ContentAsset")),
                        }
                    }
                    _ => return Err(error(format!("DataAsset has no field '{name}'"))),
                }
            }
            (Self::Rules(rules), name) => rules_set(&mut rules.borrow_mut(), name, &value)?,
            (Self::Host(host), "ping") => host.borrow_mut().ping = int_value(&value)?,
            (Self::Host(host), "port") => host.borrow_mut().port = int_value(&value)?,
            (Self::Schematic(schematic), "width") => {
                schematic.borrow_mut().width = int_value(&value)?
            }
            (Self::Schematic(schematic), "height") => {
                schematic.borrow_mut().height = int_value(&value)?
            }
            (Self::Schematic(schematic), "file") => {
                schematic.borrow_mut().file = match value {
                    HostValue::Null => None,
                    HostValue::Object(HostObject::Fi(file)) => Some(file),
                    _ => return Err(error("Expected Fi or null")),
                };
            }
            (Self::Schematic(schematic), "labels") => {
                let HostValue::Object(HostObject::SchematicCollection(
                    super::console_schematic_collections::SchematicCollectionObject::Labels(labels)
                )) = value else { return Err(error("Expected Seq<String>")); };
                schematic.borrow_mut().labels = labels;
            }
            (Self::Schematic(schematic), "tags") => {
                let HostValue::Object(HostObject::RuleCollection(
                    super::console_rule_children::RuleCollectionObject::Tags(tags)
                )) = value else { return Err(error("Expected StringMap")); };
                schematic.borrow_mut().tags = tags;
            }
            (Self::MenuResult(result), "token") => result.borrow_mut().token = long_arg(&value)?,
            (Self::MenuResult(result), "result") => {
                result.borrow_mut().result = optional_arg(&value, string_value)?
            }
            (Self::MenuResult(result), "values") => {
                let HostValue::Object(HostObject::EventField(Self::MenuValues(values))) = value
                else {
                    return Err(error("Expected the native menu values ObjectMap"));
                };
                result.borrow_mut().values = values;
            }
            _ => {
                return Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                )));
            }
        }
        Ok(())
    }
    pub fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match self {
            Self::Configuration(value) => value.call(name, args),
            Self::MultiPacker(value) => Ok(match name {
                "has" => {
                    arity(args, 1)?;
                    HostValue::Bool(value.borrow().has(&string_value(&args[0])?))
                }
                "registerOutlined" => {
                    arity(args, 1)?;
                    HostValue::Bool(
                        value
                            .borrow_mut()
                            .register_outlined(string_value(&args[0])?),
                    )
                }
                "isOutlined" => {
                    arity(args, 1)?;
                    HostValue::Bool(value.borrow().is_outlined(&string_value(&args[0])?))
                }
                "dispose" => {
                    arity(args, 0)?;
                    value.borrow_mut().dispose();
                    HostValue::Undefined
                }
                "equals" => {
                    arity(args, 1)?;
                    HostValue::Bool(
                        matches!(&args[0],HostValue::Object(HostObject::EventField(Self::MultiPacker(other))) if value.ptr_eq(other)),
                    )
                }
                _ => return Err(error(format!("MultiPacker has no method '{name}'"))),
            }),
            Self::NetConnection(value) => match name {
                "equals" => {
                    arity(args, 1)?;
                    Ok(HostValue::Bool(
                        matches!(&args[0],HostValue::Object(HostObject::EventField(Self::NetConnection(other))) if value==other),
                    ))
                }
                _ => Err(error(format!("NetConnection has no method '{name}'"))),
            },
            Self::ConnectPacket(value) => match name {
                "equals" => {
                    arity(args, 1)?;
                    Ok(HostValue::Bool(
                        matches!(&args[0],HostValue::Object(HostObject::EventField(Self::ConnectPacket(other))) if value==other),
                    ))
                }
                _ => Err(error(format!("ConnectPacket has no method '{name}'"))),
            },
            Self::GamemodeClass => match name {
                "values" => {
                    arity(args, 0)?;
                    Ok(HostValue::Array(
                        crate::game::Gamemode::ALL
                            .into_iter()
                            .map(|value| event_field(Self::Gamemode(value)))
                            .collect(),
                    ))
                }
                "valueOf" => {
                    arity(args, 1)?;
                    self.get(&string_value(&args[0])?)
                }
                _ => Err(error(format!("Gamemode has no static method '{name}'"))),
            },
            Self::Gamemode(value) => Ok(match name {
                "name" => {
                    arity(args, 0)?;
                    HostValue::String(value.name().into())
                }
                "ordinal" => {
                    arity(args, 0)?;
                    number_value(*value as i32)
                }
                "apply" => {
                    arity(args, 1)?;
                    let rules = rules_arg(&args[0])?;
                    value.apply(&mut rules.borrow_mut());
                    event_field(Self::Rules(rules))
                }
                _ => return Err(error(format!("Gamemode has no method '{name}'"))),
            }),
            Self::Sector(value) => Ok(match name {
                "hasSave" => {
                    arity(args, 0)?;
                    HostValue::Bool(value.borrow().has_save())
                }
                "isNear" => {
                    arity(args, 1)?;
                    let other = sector_arg(&args[0])?;
                    HostValue::Bool(value.borrow().is_near(&other.borrow()))
                }
                "equals" => {
                    arity(args, 1)?;
                    HostValue::Bool(
                        matches!(&args[0],HostValue::Object(HostObject::EventField(Self::Sector(other))) if value==other),
                    )
                }
                _ => return Err(error(format!("Sector has no method '{name}'"))),
            }),
            Self::AssetSeq(value) => Ok(match name {
                "get" => {
                    arity(args, 1)?;
                    let values = value.borrow();
                    let index = asset_seq_index(&args[0], values.len())?;
                    event_field(Self::Asset(values[index].clone()))
                }
                "set" => {
                    arity(args, 2)?;
                    let asset = asset_arg(&args[1])?;
                    let mut values = value.borrow_mut();
                    let index = asset_seq_index(&args[0], values.len())?;
                    values[index] = asset;
                    HostValue::Undefined
                }
                "add" => {
                    arity(args, 1)?;
                    value.borrow_mut().push(asset_arg(&args[0])?);
                    event_field(self.clone())
                }
                "clear" => {
                    arity(args, 0)?;
                    value.borrow_mut().clear();
                    event_field(self.clone())
                }
                "remove" => {
                    match args.len() {
                        1 => {}
                        2 => {
                            bool_value(&args[1])?;
                        }
                        _ => return Err(error("Seq.remove expects 1 or 2 arguments")),
                    };
                    if matches!(&args[0], HostValue::Number(_)) && args.len() == 1 {
                        let mut values = value.borrow_mut();
                        let index = asset_seq_index(&args[0], values.len())?;
                        event_field(Self::Asset(values.remove(index)))
                    } else {
                        let asset = asset_arg(&args[0])?;
                        let mut values = value.borrow_mut();
                        let index = values.iter().position(|item| item == &asset);
                        if let Some(index) = index {
                            values.remove(index);
                            HostValue::Bool(true)
                        } else {
                            HostValue::Bool(false)
                        }
                    }
                }
                "contains" => {
                    match args.len() {
                        1 => {}
                        2 => {
                            bool_value(&args[1])?;
                        }
                        _ => return Err(error("Seq.contains expects 1 or 2 arguments")),
                    };
                    let asset = asset_arg(&args[0])?;
                    HostValue::Bool(value.borrow().contains(&asset))
                }
                "isEmpty" => {
                    arity(args, 0)?;
                    HostValue::Bool(value.is_empty())
                }
                "any" => {
                    arity(args, 0)?;
                    HostValue::Bool(!value.is_empty())
                }
                "first" => {
                    arity(args, 0)?;
                    let values = value.borrow();
                    event_field(Self::Asset(
                        values
                            .first()
                            .cloned()
                            .ok_or_else(|| error("Seq is empty"))?,
                    ))
                }
                "peek" => {
                    arity(args, 0)?;
                    let values = value.borrow();
                    event_field(Self::Asset(
                        values
                            .last()
                            .cloned()
                            .ok_or_else(|| error("Seq is empty"))?,
                    ))
                }
                "reverse" => {
                    arity(args, 0)?;
                    value.borrow_mut().reverse();
                    event_field(self.clone())
                }
                _ => return Err(error(format!("Seq has no method '{name}'"))),
            }),
            Self::Asset(value) => Ok(match name {
                "getType" => {
                    arity(args, 0)?;
                    event_field(Self::DataAssetType(value.base().asset_type))
                }
                "getFullPath" => {
                    arity(args, 0)?;
                    HostValue::String(value.full_path())
                }
                "isAlwaysEmbedded" => {
                    arity(args, 0)?;
                    HostValue::Bool(value.base().is_always_embedded())
                }
                "setPath" => {
                    arity(args, 1)?;
                    value.base_mut().set_path(&string_value(&args[0])?);
                    HostValue::Undefined
                }
                "equals" => {
                    arity(args, 1)?;
                    HostValue::Bool(
                        matches!(&args[0],HostValue::Object(HostObject::EventField(Self::Asset(other))) if value==other),
                    )
                }
                _ => return Err(error(format!("DataAsset has no method '{name}'"))),
            }),
            Self::DataAssetTypeClass => match name {
                "values" => {
                    arity(args, 0)?;
                    Ok(HostValue::Array(
                        crate::modding::data::DataAssetType::ALL
                            .into_iter()
                            .map(|value| event_field(Self::DataAssetType(value)))
                            .collect(),
                    ))
                }
                "valueOf" => {
                    arity(args, 1)?;
                    self.get(&string_value(&args[0])?)
                }
                _ => Err(error(format!(
                    "DataAssetType has no static method '{name}'"
                ))),
            },
            Self::DataAssetType(value) => Ok(match name {
                "name" => {
                    arity(args, 0)?;
                    HostValue::String(value.name().into())
                }
                "ordinal" => {
                    arity(args, 0)?;
                    number_value(*value as i32)
                }
                "create" => {
                    arity(args, 0)?;
                    event_field(Self::Asset(crate::modding::data::AssetRef::new(
                        value.create(),
                    )))
                }
                _ => return Err(error(format!("DataAssetType has no method '{name}'"))),
            }),
            Self::Rules(value) => {
                if name == "mode" {
                    arity(args, 0)?;
                    return Ok(event_field(Self::Gamemode(value.borrow().mode())));
                }
                arity(args, 1)?;
                if name == "equals" {
                    return Ok(HostValue::Bool(
                        matches!(&args[0], HostValue::Object(HostObject::EventField(Self::Rules(other))) if value == other),
                    ));
                }
                let value = value.borrow();
                Ok(match name {
                    "hasEnv" => HostValue::Bool(value.has_env(int_value(&args[0])?)),
                    "buildRadius" => {
                        HostValue::Number(value.build_radius(team_arg(&args[0])?) as f64)
                    }
                    "unitBuildSpeed" => {
                        HostValue::Number(value.unit_build_speed(team_arg(&args[0])?) as f64)
                    }
                    "unitCost" => HostValue::Number(value.unit_cost(team_arg(&args[0])?) as f64),
                    "unitDamage" => {
                        HostValue::Number(value.unit_damage(team_arg(&args[0])?) as f64)
                    }
                    "unitHealth" => {
                        HostValue::Number(value.unit_health(team_arg(&args[0])?) as f64)
                    }
                    "unitCrashDamage" => {
                        HostValue::Number(value.unit_crash_damage(team_arg(&args[0])?) as f64)
                    }
                    "unitMineSpeed" => {
                        HostValue::Number(value.unit_mine_speed(team_arg(&args[0])?) as f64)
                    }
                    "blockHealth" => {
                        HostValue::Number(value.block_health(team_arg(&args[0])?) as f64)
                    }
                    "blockDamage" => {
                        HostValue::Number(value.block_damage(team_arg(&args[0])?) as f64)
                    }
                    "buildSpeed" => {
                        HostValue::Number(value.build_speed(team_arg(&args[0])?) as f64)
                    }
                    "unitActivationDelay" => {
                        HostValue::Number(value.unit_activation_delay(team_arg(&args[0])?) as f64)
                    }
                    "isInfiniteResources" => {
                        HostValue::Bool(value.is_infinite_resources(team_arg(&args[0])?))
                    }
                    "isBlockBanned" => {
                        let crate::ctype::ContentValue::Block(block) = content_arg(&args[0])?
                        else {
                            return Err(error("Expected Block"));
                        };
                        HostValue::Bool(value.is_block_banned(&block))
                    }
                    "isUnitBanned" => {
                        let crate::ctype::ContentValue::Unit(unit) = content_arg(&args[0])? else {
                            return Err(error("Expected UnitType"));
                        };
                        HostValue::Bool(value.is_unit_banned(&unit))
                    }
                    _ => return Err(error(format!("Rules has no method '{name}'"))),
                })
            }
            Self::Host(value) => match name {
                "equals" => {
                    arity(args, 1)?;
                    Ok(HostValue::Bool(
                        matches!(&args[0], HostValue::Object(HostObject::EventField(Self::Host(other))) if value == other),
                    ))
                }
                _ => Err(error(format!("Host has no method '{name}'"))),
            },
            Self::Schematic(value) => {
                if name == "equals" {
                    arity(args, 1)?;
                    return Ok(HostValue::Bool(
                        matches!(&args[0], HostValue::Object(HostObject::EventField(Self::Schematic(other))) if std::rc::Rc::ptr_eq(value, other)),
                    ));
                }
                if name == "compareTo" {
                    arity(args, 1)?;
                    let other = schematic_arg(&args[0])?;
                    let value = value.borrow();
                    let other = other.borrow();
                    let left: Vec<u16> = value.name().encode_utf16().collect();
                    let right: Vec<u16> = other.name().encode_utf16().collect();
                    let difference = left
                        .iter()
                        .zip(&right)
                        .find_map(|(a, b)| (a != b).then_some(*a as i32 - *b as i32))
                        .unwrap_or(left.len() as i32 - right.len() as i32);
                    return Ok(number_value(difference));
                }
                arity(args, 0)?;
                let value = value.borrow();
                Ok(match name {
                    "name" => HostValue::String(value.name().to_owned()),
                    "description" => HostValue::String(value.description().to_owned()),
                    "getSteamID" => {
                        optional_value(value.steam_id(), HostValue::String)
                    }
                    "steamTitle" => HostValue::String(value.steam_title().to_owned()),
                    "steamDescription" => HostValue::String(value.steam_description().to_owned()),
                    "steamTag" => HostValue::String(value.steam_tag().to_owned()),
                    _ => {
                        return Err(error(format!(
                            "{} has no method '{name}'",
                            self.class_name()
                        )));
                    }
                })
            }
            Self::AdminActionClass => match name {
                "values" => {
                    arity(args, 0)?;
                    Ok(HostValue::Array(
                        crate::net::packets::AdminAction::ALL
                            .into_iter()
                            .map(|value| event_field(Self::AdminAction(value)))
                            .collect(),
                    ))
                }
                "valueOf" => {
                    arity(args, 1)?;
                    self.get(&string_value(&args[0])?)
                }
                _ => Err(error(format!(
                    "{} has no method '{name}'",
                    self.class_name()
                ))),
            },
            Self::AdminAction(value) => Ok(match name {
                "name" => {
                    arity(args, 0)?;
                    HostValue::String(admin_action_name(*value).into())
                }
                "ordinal" => {
                    arity(args, 0)?;
                    number_value(*value as i32)
                }
                "compareTo" => {
                    arity(args, 1)?;
                    number_value(*value as i32 - admin_action_arg(&args[0])? as i32)
                }
                "equals" => {
                    arity(args, 1)?;
                    HostValue::Bool(
                        matches!(&args[0], HostValue::Object(HostObject::EventField(Self::AdminAction(other))) if value == other),
                    )
                }
                _ => {
                    return Err(error(format!(
                        "{} has no method '{name}'",
                        self.class_name()
                    )));
                }
            }),
            Self::MenuResultClass => match name {
                "<init>" => {
                    let result = match args.len() {
                        0 => None,
                        1 => optional_arg(&args[0], string_value)?,
                        _ => return Err(error("MenuResult expects 0 or 1 arguments")),
                    };
                    Ok(event_field(Self::MenuResult(
                        crate::ui::menu_builder::MenuResult::new(result),
                    )))
                }
                _ => Err(error(format!("MenuResult has no static method '{name}'"))),
            },
            Self::MenuResult(value) => Ok(match name {
                "wasCancelled" => {
                    arity(args, 0)?;
                    HostValue::Bool(value.was_cancelled())
                }
                "is" => {
                    arity(args, 1)?;
                    HostValue::Bool(value.is(optional_arg(&args[0], string_value)?.as_deref()))
                }
                "getString" => {
                    let default = match args.len() {
                        1 => None,
                        2 => optional_arg(&args[1], string_value)?,
                        _ => return Err(error("getString expects 1 or 2 arguments")),
                    };
                    optional_value(
                        value.get_string(&string_value(&args[0])?).or(default),
                        HostValue::String,
                    )
                }
                "getFloat" => {
                    let default = match args.len() {
                        1 => 0.0,
                        2 => float_arg(&args[1])?,
                        _ => return Err(error("getFloat expects 1 or 2 arguments")),
                    };
                    HostValue::Number(value.get_float(&string_value(&args[0])?, default) as f64)
                }
                "getBool" => {
                    let default = match args.len() {
                        1 => false,
                        2 => bool_value(&args[1])?,
                        _ => return Err(error("getBool expects 1 or 2 arguments")),
                    };
                    HostValue::Bool(value.get_bool(&string_value(&args[0])?, default))
                }
                "equals" => {
                    arity(args, 1)?;
                    HostValue::Bool(
                        matches!(&args[0], HostValue::Object(HostObject::EventField(Self::MenuResult(other))) if value.ptr_eq(other)),
                    )
                }
                _ => return Err(error(format!("MenuResult has no method '{name}'"))),
            }),
            Self::MenuValues(value) => Ok(match name {
                "get" => {
                    let default = match args.len() {
                        1 => HostValue::Null,
                        2 => args[1].clone(),
                        _ => return Err(error("ObjectMap.get expects 1 or 2 arguments")),
                    };
                    value
                        .borrow()
                        .get(&string_value(&args[0])?)
                        .cloned()
                        .map_or(default, menu_value)
                }
                "put" => {
                    arity(args, 2)?;
                    optional_value(
                        value
                            .borrow_mut()
                            .insert(string_value(&args[0])?, menu_arg(&args[1])?),
                        menu_value,
                    )
                }
                "remove" => {
                    arity(args, 1)?;
                    optional_value(
                        value.borrow_mut().remove(&string_value(&args[0])?),
                        menu_value,
                    )
                }
                "clear" => {
                    arity(args, 0)?;
                    value.borrow_mut().clear();
                    HostValue::Undefined
                }
                "containsKey" => {
                    arity(args, 1)?;
                    HostValue::Bool(value.borrow().contains_key(&string_value(&args[0])?))
                }
                "isEmpty" => {
                    arity(args, 0)?;
                    HostValue::Bool(value.borrow().is_empty())
                }
                "notEmpty" => {
                    arity(args, 0)?;
                    HostValue::Bool(!value.borrow().is_empty())
                }
                _ => return Err(error(format!("ObjectMap has no method '{name}'"))),
            }),
        }
    }
    pub fn display_string(
        &self,
        planets: &[crate::type_::Planet],
        presets: &[crate::type_::SectorPreset],
        bundle: &crate::ui::bundle::Bundle,
    ) -> String {
        match self {
            Self::Configuration(value) => value.display_string(),
            Self::MultiPacker(value) => {
                format!("mindustry.graphics.MultiPacker@{:x}", value.allocation_id())
            }
            Self::NetConnection(value) => {
                format!("mindustry.net.NetConnection@{:x}", value.allocation_id())
            }
            Self::ConnectPacket(value) => format!(
                "mindustry.net.Packets$ConnectPacket@{:x}",
                value.allocation_id()
            ),
            Self::GamemodeClass => "class mindustry.game.Gamemode".into(),
            Self::Gamemode(value) => bundle
                .resolve(&format!("@mode.{}.name", value.name()))
                .to_owned(),
            Self::Sector(value) => {
                let value = value.borrow();
                let planet = planets
                    .iter()
                    .find(|planet| planet.declaration_key().id == value.key.planet)
                    .unwrap();
                let preset = value
                    .preset
                    .and_then(|id| presets.iter().find(|preset| preset.id() == id));
                format!(
                    "{}#{} ({})",
                    planet.name,
                    value.key.id,
                    value.name(planet, preset)
                )
            }
            Self::AssetSeq(value) => {
                let text = value
                    .borrow()
                    .iter()
                    .map(|value| {
                        Self::Asset(value.clone()).display_string(planets, presets, bundle)
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{text}]")
            }
            Self::Asset(value) => format!(
                "{}{{{}}}",
                self.class_name().rsplit('.').next().unwrap(),
                value.base().path
            ),
            Self::DataAssetTypeClass => "class mindustry.mod.data.DataAssetType".into(),
            Self::DataAssetType(value) => value.name().into(),
            Self::Rules(value) => format!("mindustry.game.Rules@{:x}", value.allocation_id()),
            Self::Host(value) => format!("mindustry.net.Host@{:x}", value.allocation_id()),
            Self::Schematic(value) => format!(
                "mindustry.game.Schematic@{:x}",
                std::rc::Rc::as_ptr(value) as usize
            ),
            Self::AdminActionClass => "class mindustry.net.Packets$AdminAction".into(),
            Self::AdminAction(value) => admin_action_name(*value).into(),
            Self::MenuResultClass => "class mindustry.ui.builder.MenuResult".into(),
            Self::MenuResult(value) => {
                let value = value.borrow();
                format!(
                    "MenuResult{{token={}, result='{}', values={}}}",
                    value.token,
                    value.result.as_deref().unwrap_or("null"),
                    Self::MenuValues(value.values.clone()).display_string(planets, presets, bundle)
                )
            }
            Self::MenuValues(value) => {
                use crate::ui::menu_builder::MenuValue;
                let entries = value
                    .borrow()
                    .iter()
                    .map(|(key, value)| {
                        let value = match value {
                            MenuValue::Float(value) => {
                                crate::arc::util::floating_decimal::float_to_java_string(*value)
                            }
                            MenuValue::Bool(value) => value.to_string(),
                            MenuValue::String(value) => value.clone(),
                        };
                        format!("{key}={value}")
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{{{entries}}}")
            }
        }
    }
}

macro_rules! event_classes {($($name:ident),* $(,)?)=>{
    pub const CLASS_NAMES:&[&str]=&[$(stringify!($name)),*];
    #[derive(Clone,Debug)]
    pub enum ScriptEventObject{$($name($name)),*}
    impl ScriptEventObject{
        pub fn class_name(&self)->&'static str{match self{$(Self::$name(_)=>stringify!($name)),*}}
        pub fn full_name(&self)->&'static str{match self{$(Self::$name(_)=>concat!("mindustry.game.EventType.",stringify!($name))),*}}
        pub fn allocation_id(&self)->usize{match self{$(Self::$name(event)=>event.allocation_id()),*}}
        pub fn identity_key(&self)->String{format!("event:{}:{}",self.class_name(),self.allocation_id())}
        pub fn fire_frame(&self,world:&mut crate::core::World,units:&mut crate::entities::UnitWorld,combat:&mut crate::entities::CombatWorld,frame:&mut crate::core::runtime_context::UnitFrameContext<'_,'_>)->Result<(),HostError>{match self{$(Self::$name(event)=>{let mut event=event.clone();frame.fire_event(world,units,combat,&mut event,None,None).map_err(|e|error(e.to_string()))}),*}}
        pub fn fire_as(&self,class:&str,bus:&SimulationEventBus,context:&mut SimulationEventContext<'_>)->Result<(),HostError>{let class=class_type_id(class)?;match self{$(Self::$name(event)=>{let mut event=event.clone();bus.fire_erased_class(class,context,&mut event).map_err(|e|error(e.to_string()))}),*}}
        pub fn fire(&self,bus:&SimulationEventBus,context:&mut SimulationEventContext<'_>)->Result<(),HostError>{match self{$(Self::$name(event)=>{let mut event=event.clone();bus.fire(context,&mut event).map_err(|e|error(e.to_string()))}),*}}
    }
    pub(super) enum RegisteredListener{$($name(WeakEventListener<SimulationEvents,$name>)),*}
    impl RegisteredListener{
        pub fn class_name(&self)->&'static str{match self{$(Self::$name(_)=>stringify!($name)),*}}
        pub fn remove(&self,bus:&SimulationEventBus)->bool{match self{$(Self::$name(listener)=>listener.upgrade().is_some_and(|listener|bus.remove(&listener))),*}}
    }
    pub fn class_full_name(class:&str)->Result<&'static str,HostError>{match class{$(stringify!($name)=>Ok(concat!("mindustry.game.EventType.",stringify!($name)))),*,_=>Err(error(format!("Unknown event class '{class}'")))}}
    pub fn class_type_id(class:&str)->Result<std::any::TypeId,HostError>{match class{$(stringify!($name)=>Ok(std::any::TypeId::of::<$name>())),*,_=>Err(error(format!("Unknown event class '{class}'")))}}
    pub(super) fn register_class(bus:&SimulationEventBus,class:&str,callback:CallbackLease)->Result<RegisteredListener,HostError>{
        match class{$(stringify!($name)=>{
            let listener=EventListener::<SimulationEvents,$name>::new(move |bus,context,event|{
                callback.dispatch(object(HostObject::Event(ScriptEventObject::$name(event.clone()))),&mut EventRuntime{context,bus}).map_err(std::io::Error::other)
            });
            bus.on(&listener);Ok(RegisteredListener::$name(listener.downgrade()))
        }),*,_=>Err(error(format!("Unknown shared event class '{class}'")))}
    }
};}
event_classes! {
    WinEvent,
    LoseEvent,
    ResizeEvent,
    MapMakeEvent,
    MapPublishEvent,
    SaveWriteEvent,
    ClientCreateEvent,
    ServerLoadEvent,
    DisposeEvent,
    PlayEvent,
    ResetEvent,
    HostEvent,
    WaveEvent,
    TurnEvent,
    LineConfirmEvent,
    BlockInfoEvent,
    ContentInitEvent,
    AtlasPackEvent,
    ModContentLoadEvent,
    ClientLoadEvent,
    MusicRegisterEvent,
    FileTreeInitEvent,
    WorldLoadEvent,
    WorldLoadBeginEvent,
    WorldLoadEndEvent,
    DataPatchLoadEvent,
    TextureStreamEvent,
    SaveLoadEvent,
    SectorLoseEvent,
    SectorInvasionEvent,
    LaunchItemEvent,
    SectorLaunchEvent,
    SectorLaunchLoadoutEvent,
    SchematicCreateEvent,
    ClientPreConnectEvent,
    ClientServerConnectEvent,
    MenuOptionChooseEvent,
    MenuBuilderOptionChooseEvent,
    TextInputEvent,
    PlayerChatEvent,
    ClientChatEvent,
    SectorCaptureEvent,
    WithdrawEvent,
    DepositEvent,
    ConfigEvent,
    TapEvent,
    PickupEvent,
    PayloadDropEvent,
    UnitControlEvent,
    BuildingCommandEvent,
    GameOverEvent,
    BuildDamageEvent,
    BulletCreateEvent,
    TilePreChangeEvent,
    TileChangeEvent,
    BuildTeamChangeEvent,
    CoreChangeEvent,
    StateChangeEvent,
    UnlockEvent,
    ResearchEvent,
    RulesLoadEvent,
    BlockBuildBeginEvent,
    BlockBuildEndEvent,
    BuildRotateEvent,
    BuildSelectEvent,
    BlockDestroyEvent,
    GeneratorPressureExplodeEvent,
    BuildingBulletDestroyEvent,
    UnitDestroyEvent,
    UnitBulletDestroyEvent,
    UnitDamageEvent,
    UnitDrownEvent,
    UnitCreateEvent,
    UnitSpawnEvent,
    UnitUnloadEvent,
    UnitChangeEvent,
    ConnectionEvent,
    ConnectPacketEvent,
    PlayerConnectionConfirmed,
    PlayerJoin,
    PlayerConnect,
    PlayerLeave,
    PlayerBanEvent,
    PlayerUnbanEvent,
    PlayerIpBanEvent,
    PlayerIpUnbanEvent,
    AdminRequestEvent
}
impl ScriptEventObject {
    pub fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::WinEvent(_) => &[],
            Self::LoseEvent(_) => &[],
            Self::ResizeEvent(_) => &[],
            Self::MapMakeEvent(_) => &[],
            Self::MapPublishEvent(_) => &[],
            Self::SaveWriteEvent(_) => &[],
            Self::ClientCreateEvent(_) => &[],
            Self::ServerLoadEvent(_) => &[],
            Self::DisposeEvent(_) => &[],
            Self::PlayEvent(_) => &[],
            Self::ResetEvent(_) => &[],
            Self::HostEvent(_) => &[],
            Self::WaveEvent(_) => &[],
            Self::TurnEvent(_) => &[],
            Self::LineConfirmEvent(_) => &[],
            Self::BlockInfoEvent(_) => &[],
            Self::ContentInitEvent(_) => &[],
            Self::AtlasPackEvent(_) => &["multiPacker"],
            Self::ModContentLoadEvent(_) => &[],
            Self::ClientLoadEvent(_) => &[],
            Self::MusicRegisterEvent(_) => &[],
            Self::FileTreeInitEvent(_) => &[],
            Self::WorldLoadEvent(_) => &[],
            Self::WorldLoadBeginEvent(_) => &[],
            Self::WorldLoadEndEvent(_) => &[],
            Self::DataPatchLoadEvent(_) => &["assets"],
            Self::TextureStreamEvent(_) => &["name"],
            Self::SaveLoadEvent(_) => &["isMap"],
            Self::SectorLoseEvent(_) => &["sector"],
            Self::SectorInvasionEvent(_) => &["sector"],
            Self::LaunchItemEvent(_) => &["stack"],
            Self::SectorLaunchEvent(_) => &["sector"],
            Self::SectorLaunchLoadoutEvent(_) => &["sector", "from", "loadout"],
            Self::SchematicCreateEvent(_) => &["schematic"],
            Self::ClientPreConnectEvent(_) => &["host"],
            Self::ClientServerConnectEvent(_) => &["ip", "port"],
            Self::MenuOptionChooseEvent(_) => &["player", "menuId", "option"],
            Self::MenuBuilderOptionChooseEvent(_) => &["player", "menuId", "result"],
            Self::TextInputEvent(_) => &["player", "textInputId", "text"],
            Self::PlayerChatEvent(_) => &["player", "message"],
            Self::ClientChatEvent(_) => &["message"],
            Self::SectorCaptureEvent(_) => &["sector", "initialCapture"],
            Self::WithdrawEvent(_) => &["tile", "player", "item", "amount"],
            Self::DepositEvent(_) => &["tile", "player", "item", "amount"],
            Self::ConfigEvent(_) => &["tile", "player", "value"],
            Self::TapEvent(_) => &["player", "tile"],
            Self::PickupEvent(_) => &["carrier", "unit", "build"],
            Self::PayloadDropEvent(_) => &["carrier", "unit", "build"],
            Self::UnitControlEvent(_) => &["player", "unit"],
            Self::BuildingCommandEvent(_) => &["player", "building", "position"],
            Self::GameOverEvent(_) => &["winner"],
            Self::BuildDamageEvent(_) => &["build", "source"],
            Self::BulletCreateEvent(_) => &["bullet"],
            Self::TilePreChangeEvent(_) => &["tile"],
            Self::TileChangeEvent(_) => &["tile"],
            Self::BuildTeamChangeEvent(_) => &["previous", "build"],
            Self::CoreChangeEvent(_) => &["core"],
            Self::StateChangeEvent(_) => &["from", "to"],
            Self::UnlockEvent(_) => &["content"],
            Self::ResearchEvent(_) => &["content"],
            Self::RulesLoadEvent(_) => &["rules", "fromSave"],
            Self::BlockBuildBeginEvent(_) => &["tile", "team", "unit", "breaking"],
            Self::BlockBuildEndEvent(_) => &["tile", "team", "unit", "breaking", "config"],
            Self::BuildRotateEvent(_) => &["build", "unit", "previous"],
            Self::BuildSelectEvent(_) => &["tile", "team", "builder", "breaking"],
            Self::BlockDestroyEvent(_) => &["tile"],
            Self::GeneratorPressureExplodeEvent(_) => &["build"],
            Self::BuildingBulletDestroyEvent(_) => &["build", "bullet"],
            Self::UnitDestroyEvent(_) => &["unit"],
            Self::UnitBulletDestroyEvent(_) => &["unit", "bullet"],
            Self::UnitDamageEvent(_) => &["unit", "bullet"],
            Self::UnitDrownEvent(_) => &["unit"],
            Self::UnitCreateEvent(_) => &["unit", "spawner", "spawnerUnit"],
            Self::UnitSpawnEvent(_) => &["unit"],
            Self::UnitUnloadEvent(_) => &["unit"],
            Self::UnitChangeEvent(_) => &["player", "unit"],
            Self::ConnectionEvent(_) => &["connection"],
            Self::ConnectPacketEvent(_) => &["connection", "packet"],
            Self::PlayerConnectionConfirmed(_) => &["player"],
            Self::PlayerJoin(_) => &["player"],
            Self::PlayerConnect(_) => &["player"],
            Self::PlayerLeave(_) => &["player"],
            Self::PlayerBanEvent(_) => &["player", "uuid"],
            Self::PlayerUnbanEvent(_) => &["player", "uuid"],
            Self::PlayerIpBanEvent(_) => &["ip"],
            Self::PlayerIpUnbanEvent(_) => &["ip"],
            Self::AdminRequestEvent(_) => &["player", "other", "action"],
        }
    }
    pub fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match self {
            Self::WinEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::LoseEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ResizeEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::MapMakeEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::MapPublishEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SaveWriteEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ClientCreateEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ServerLoadEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::DisposeEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ResetEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::HostEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::WaveEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::TurnEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::LineConfirmEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BlockInfoEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ContentInitEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::AtlasPackEvent(event) => match name {
                "multiPacker" => Ok(event_field(EventFieldObject::MultiPacker(
                    event.multi_packer(),
                ))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ModContentLoadEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ClientLoadEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::MusicRegisterEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::FileTreeInitEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::WorldLoadEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::WorldLoadBeginEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::WorldLoadEndEvent(event) => match name {
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::DataPatchLoadEvent(event) => match name {
                "assets" => Ok(event_field(EventFieldObject::AssetSeq(event.assets()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::TextureStreamEvent(event) => match name {
                "name" => Ok(HostValue::String(event.name())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SaveLoadEvent(event) => match name {
                "isMap" => Ok(HostValue::Bool(event.is_map())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SectorLoseEvent(event) => match name {
                "sector" => Ok(event_field(EventFieldObject::Sector(event.sector()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SectorInvasionEvent(event) => match name {
                "sector" => Ok(event_field(EventFieldObject::Sector(event.sector()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::LaunchItemEvent(event) => match name {
                "stack" => Ok(object(HostObject::ItemStack(event.stack()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SectorLaunchEvent(event) => match name {
                "sector" => Ok(event_field(EventFieldObject::Sector(event.sector()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SectorLaunchLoadoutEvent(event) => match name {
                "sector" => Ok(event_field(EventFieldObject::Sector(event.sector()))),
                "from" => Ok(event_field(EventFieldObject::Sector(event.from()))),
                "loadout" => Ok(event_field(EventFieldObject::Schematic(event.loadout()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SchematicCreateEvent(event) => match name {
                "schematic" => Ok(event_field(EventFieldObject::Schematic(event.schematic()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ClientPreConnectEvent(event) => match name {
                "host" => Ok(event_field(EventFieldObject::Host(event.host()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ClientServerConnectEvent(event) => match name {
                "ip" => Ok(HostValue::String(event.ip())),
                "port" => Ok(number_value(event.port())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::MenuOptionChooseEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "menuId" => Ok(number_value(event.menu_id())),
                "option" => Ok(number_value(event.option())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::MenuBuilderOptionChooseEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "menuId" => Ok(number_value(event.menu_id())),
                "result" => Ok(event_field(EventFieldObject::MenuResult(event.result()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::TextInputEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "textInputId" => Ok(number_value(event.text_input_id())),
                "text" => Ok(optional_value(event.text(), HostValue::String)),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerChatEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "message" => Ok(HostValue::String(event.message())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ClientChatEvent(event) => match name {
                "message" => Ok(HostValue::String(event.message())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::SectorCaptureEvent(event) => match name {
                "sector" => Ok(event_field(EventFieldObject::Sector(event.sector()))),
                "initialCapture" => Ok(HostValue::Bool(event.initial_capture())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::WithdrawEvent(event) => match name {
                "tile" => Ok(object(HostObject::Building(event.tile()))),
                "player" => Ok(object(HostObject::Player(event.player()))),
                "item" => Ok(object(HostObject::Content(
                    crate::ctype::ContentValue::Item(event.item()),
                ))),
                "amount" => Ok(number_value(event.amount())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::DepositEvent(event) => match name {
                "tile" => Ok(object(HostObject::Building(event.tile()))),
                "player" => Ok(object(HostObject::Player(event.player()))),
                "item" => Ok(object(HostObject::Content(
                    crate::ctype::ContentValue::Item(event.item()),
                ))),
                "amount" => Ok(number_value(event.amount())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ConfigEvent(event) => match name {
                "tile" => Ok(object(HostObject::Building(event.tile()))),
                "player" => Ok(optional_value(event.player(), |value| {
                    object(HostObject::Player(value))
                })),
                "value" => Ok(config_value(&event.fields().value)?),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::TapEvent(event) => match name {
                "player" => Ok(optional_value(event.player(), |value| {
                    object(HostObject::Player(value))
                })),
                "tile" => Ok(object(HostObject::Tile(event.tile()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PickupEvent(event) => match name {
                "carrier" => Ok(object(HostObject::Unit(event.carrier()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "build" => Ok(optional_value(event.build(), |value| {
                    object(HostObject::Building(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PayloadDropEvent(event) => match name {
                "carrier" => Ok(object(HostObject::Unit(event.carrier()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "build" => Ok(optional_value(event.build(), |value| {
                    object(HostObject::Building(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitControlEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BuildingCommandEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "building" => Ok(object(HostObject::Building(event.building()))),
                "position" => Ok(object(HostObject::CommandPosition(event.position()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::GameOverEvent(event) => match name {
                "winner" => Ok(object(HostObject::Team(event.winner()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BuildDamageEvent(event) => match name {
                "build" => Ok(optional_value(event.build(), |value| {
                    object(HostObject::Building(value))
                })),
                "source" => Ok(optional_value(event.source(), |value| {
                    object(HostObject::Bullet(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BulletCreateEvent(event) => match name {
                "bullet" => Ok(optional_value(event.bullet(), |value| {
                    object(HostObject::Bullet(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::TilePreChangeEvent(event) => match name {
                "tile" => Ok(optional_value(event.tile(), |value| {
                    object(HostObject::Tile(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::TileChangeEvent(event) => match name {
                "tile" => Ok(optional_value(event.tile(), |value| {
                    object(HostObject::Tile(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BuildTeamChangeEvent(event) => match name {
                "previous" => Ok(optional_value(event.previous(), |value| {
                    object(HostObject::Team(value))
                })),
                "build" => Ok(optional_value(event.build(), |value| {
                    object(HostObject::Building(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::CoreChangeEvent(event) => match name {
                "core" => Ok(object(HostObject::Building(event.core()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::StateChangeEvent(event) => match name {
                "from" => Ok(object(HostObject::GameStateValue(event.from()))),
                "to" => Ok(object(HostObject::GameStateValue(event.to()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnlockEvent(event) => match name {
                "content" => Ok(object(HostObject::Content(event.content()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ResearchEvent(event) => match name {
                "content" => Ok(object(HostObject::Content(event.content()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::RulesLoadEvent(event) => match name {
                "rules" => Ok(event_field(EventFieldObject::Rules(event.rules()))),
                "fromSave" => Ok(HostValue::Bool(event.from_save())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BlockBuildBeginEvent(event) => match name {
                "tile" => Ok(object(HostObject::Tile(event.tile()))),
                "team" => Ok(object(HostObject::Team(event.team()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "breaking" => Ok(HostValue::Bool(event.breaking())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BlockBuildEndEvent(event) => match name {
                "tile" => Ok(object(HostObject::Tile(event.tile()))),
                "team" => Ok(object(HostObject::Team(event.team()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "breaking" => Ok(HostValue::Bool(event.breaking())),
                "config" => Ok(config_value(&event.fields().config)?),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BuildRotateEvent(event) => match name {
                "build" => Ok(object(HostObject::Building(event.build()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "previous" => Ok(number_value(event.previous())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BuildSelectEvent(event) => match name {
                "tile" => Ok(object(HostObject::Tile(event.tile()))),
                "team" => Ok(object(HostObject::Team(event.team()))),
                "builder" => Ok(object(HostObject::Unit(event.builder()))),
                "breaking" => Ok(HostValue::Bool(event.breaking())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BlockDestroyEvent(event) => match name {
                "tile" => Ok(object(HostObject::Tile(event.tile().reference().clone()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::GeneratorPressureExplodeEvent(event) => match name {
                "build" => Ok(object(HostObject::Building(event.build()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::BuildingBulletDestroyEvent(event) => match name {
                "build" => Ok(optional_value(event.build(), |value| {
                    object(HostObject::Building(value))
                })),
                "bullet" => Ok(optional_value(event.bullet(), |value| {
                    object(HostObject::Bullet(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitDestroyEvent(event) => match name {
                "unit" => Ok(object(HostObject::Unit(event.unit()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitBulletDestroyEvent(event) => match name {
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "bullet" => Ok(optional_value(event.bullet(), |value| {
                    object(HostObject::Bullet(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitDamageEvent(event) => match name {
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                "bullet" => Ok(optional_value(event.bullet(), |value| {
                    object(HostObject::Bullet(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitDrownEvent(event) => match name {
                "unit" => Ok(object(HostObject::Unit(event.unit()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitCreateEvent(event) => match name {
                "unit" => Ok(object(HostObject::Unit(event.unit()))),
                "spawner" => Ok(optional_value(event.spawner(), |value| {
                    object(HostObject::Building(value))
                })),
                "spawnerUnit" => Ok(optional_value(event.spawner_unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitSpawnEvent(event) => match name {
                "unit" => Ok(object(HostObject::Unit(event.unit()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitUnloadEvent(event) => match name {
                "unit" => Ok(object(HostObject::Unit(event.unit()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::UnitChangeEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "unit" => Ok(optional_value(event.unit(), |value| {
                    object(HostObject::Unit(value))
                })),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ConnectionEvent(event) => match name {
                "connection" => Ok(event_field(EventFieldObject::NetConnection(
                    event.connection(),
                ))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::ConnectPacketEvent(event) => match name {
                "connection" => Ok(event_field(EventFieldObject::NetConnection(
                    event.connection(),
                ))),
                "packet" => Ok(event_field(EventFieldObject::ConnectPacket(event.packet()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerConnectionConfirmed(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerJoin(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerConnect(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerLeave(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerBanEvent(event) => match name {
                "player" => Ok(optional_value(event.player(), |value| {
                    object(HostObject::Player(value))
                })),
                "uuid" => Ok(HostValue::String(event.uuid())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerUnbanEvent(event) => match name {
                "player" => Ok(optional_value(event.player(), |value| {
                    object(HostObject::Player(value))
                })),
                "uuid" => Ok(HostValue::String(event.uuid())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerIpBanEvent(event) => match name {
                "ip" => Ok(HostValue::String(event.ip())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::PlayerIpUnbanEvent(event) => match name {
                "ip" => Ok(HostValue::String(event.ip())),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
            Self::AdminRequestEvent(event) => match name {
                "player" => Ok(object(HostObject::Player(event.player()))),
                "other" => Ok(optional_value(event.other(), |value| {
                    object(HostObject::Player(value))
                })),
                "action" => Ok(event_field(EventFieldObject::AdminAction(event.action()))),
                _ => Err(error(format!(
                    "{} has no field '{name}'",
                    self.class_name()
                ))),
            },
        }
    }
    pub fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match self {
            Self::BuildDamageEvent(event) => match name {
                "build" => {
                    event.fields_mut().build = optional_arg(&value, building_arg)?;
                    Ok(())
                }
                "source" => {
                    event.fields_mut().source = optional_arg(&value, bullet_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::BulletCreateEvent(event) => match name {
                "bullet" => {
                    event.fields_mut().bullet = optional_arg(&value, bullet_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::TilePreChangeEvent(event) => match name {
                "tile" => {
                    event.fields_mut().tile = optional_arg(&value, tile_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::TileChangeEvent(event) => match name {
                "tile" => {
                    event.fields_mut().tile = optional_arg(&value, tile_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::BuildTeamChangeEvent(event) => match name {
                "previous" => {
                    event.fields_mut().previous = optional_arg(&value, team_arg)?;
                    Ok(())
                }
                "build" => {
                    event.fields_mut().build = optional_arg(&value, building_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::CoreChangeEvent(event) => match name {
                "core" => {
                    event.fields_mut().core = building_arg(&value)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::BuildingBulletDestroyEvent(event) => match name {
                "build" => {
                    event.fields_mut().build = optional_arg(&value, building_arg)?;
                    Ok(())
                }
                "bullet" => {
                    event.fields_mut().bullet = optional_arg(&value, bullet_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::UnitBulletDestroyEvent(event) => match name {
                "unit" => {
                    event.fields_mut().unit = optional_arg(&value, unit_arg)?;
                    Ok(())
                }
                "bullet" => {
                    event.fields_mut().bullet = optional_arg(&value, bullet_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            Self::UnitDamageEvent(event) => match name {
                "unit" => {
                    event.fields_mut().unit = optional_arg(&value, unit_arg)?;
                    Ok(())
                }
                "bullet" => {
                    event.fields_mut().bullet = optional_arg(&value, bullet_arg)?;
                    Ok(())
                }
                _ => Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                ))),
            },
            _ => Err(error(format!(
                "{}.{name} is final or unknown",
                self.class_name()
            ))),
        }
    }
}
impl ScriptEventObject {
    pub fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::BuildDamageEvent(_) => &["set"],
            Self::BulletCreateEvent(_) => &["set"],
            Self::TilePreChangeEvent(_) => &["set"],
            Self::TileChangeEvent(_) => &["set"],
            Self::BuildTeamChangeEvent(_) => &["set"],
            Self::UnitDamageEvent(_) => &["set"],
            _ => &[],
        }
    }
    pub fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match (self, name) {
            (Self::BuildDamageEvent(event), "set") => {
                arity(args, 2)?;
                let build = optional_arg(argument(args, 0)?, building_arg)?;
                let source = optional_arg(argument(args, 1)?, bullet_arg)?;
                {
                    let mut fields = event.fields_mut();
                    fields.build = build;
                    fields.source = source;
                }
                Ok(object(HostObject::Event(self.clone())))
            }
            (Self::BulletCreateEvent(event), "set") => {
                arity(args, 1)?;
                let bullet = optional_arg(argument(args, 0)?, bullet_arg)?;
                {
                    let mut fields = event.fields_mut();
                    fields.bullet = bullet;
                }
                Ok(object(HostObject::Event(self.clone())))
            }
            (Self::TilePreChangeEvent(event), "set") => {
                arity(args, 1)?;
                let tile = optional_arg(argument(args, 0)?, tile_arg)?;
                {
                    let mut fields = event.fields_mut();
                    fields.tile = tile;
                }
                Ok(object(HostObject::Event(self.clone())))
            }
            (Self::TileChangeEvent(event), "set") => {
                arity(args, 1)?;
                let tile = optional_arg(argument(args, 0)?, tile_arg)?;
                {
                    let mut fields = event.fields_mut();
                    fields.tile = tile;
                }
                Ok(object(HostObject::Event(self.clone())))
            }
            (Self::BuildTeamChangeEvent(event), "set") => {
                arity(args, 2)?;
                let previous = optional_arg(argument(args, 0)?, team_arg)?;
                let build = optional_arg(argument(args, 1)?, building_arg)?;
                {
                    let mut fields = event.fields_mut();
                    fields.previous = previous;
                    fields.build = build;
                }
                Ok(object(HostObject::Event(self.clone())))
            }
            (Self::UnitDamageEvent(event), "set") => {
                arity(args, 2)?;
                let unit = optional_arg(argument(args, 0)?, unit_arg)?;
                let bullet = optional_arg(argument(args, 1)?, bullet_arg)?;
                {
                    let mut fields = event.fields_mut();
                    fields.unit = unit;
                    fields.bullet = bullet;
                }
                Ok(object(HostObject::Event(self.clone())))
            }
            _ => Err(error(format!(
                "{} has no method '{name}'",
                self.class_name()
            ))),
        }
    }
}
pub fn construct(class: &str, args: &[HostValue]) -> Result<ScriptEventObject, HostError> {
    Ok(match class {
        "WinEvent" => {
            arity(args, 0)?;
            ScriptEventObject::WinEvent(WinEvent::new())
        }
        "LoseEvent" => {
            arity(args, 0)?;
            ScriptEventObject::LoseEvent(LoseEvent::new())
        }
        "ResizeEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ResizeEvent(ResizeEvent::new())
        }
        "MapMakeEvent" => {
            arity(args, 0)?;
            ScriptEventObject::MapMakeEvent(MapMakeEvent::new())
        }
        "MapPublishEvent" => {
            arity(args, 0)?;
            ScriptEventObject::MapPublishEvent(MapPublishEvent::new())
        }
        "SaveWriteEvent" => {
            arity(args, 0)?;
            ScriptEventObject::SaveWriteEvent(SaveWriteEvent::new())
        }
        "ClientCreateEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ClientCreateEvent(ClientCreateEvent::new())
        }
        "ServerLoadEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ServerLoadEvent(ServerLoadEvent::new())
        }
        "DisposeEvent" => {
            arity(args, 0)?;
            ScriptEventObject::DisposeEvent(DisposeEvent::new())
        }
        "PlayEvent" => {
            arity(args, 0)?;
            ScriptEventObject::PlayEvent(PlayEvent::new())
        }
        "ResetEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ResetEvent(ResetEvent::new())
        }
        "HostEvent" => {
            arity(args, 0)?;
            ScriptEventObject::HostEvent(HostEvent::new())
        }
        "WaveEvent" => {
            arity(args, 0)?;
            ScriptEventObject::WaveEvent(WaveEvent::new())
        }
        "TurnEvent" => {
            arity(args, 0)?;
            ScriptEventObject::TurnEvent(TurnEvent::new())
        }
        "LineConfirmEvent" => {
            arity(args, 0)?;
            ScriptEventObject::LineConfirmEvent(LineConfirmEvent::new())
        }
        "BlockInfoEvent" => {
            arity(args, 0)?;
            ScriptEventObject::BlockInfoEvent(BlockInfoEvent::new())
        }
        "ContentInitEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ContentInitEvent(ContentInitEvent::new())
        }
        "AtlasPackEvent" => {
            arity(args, 1)?;
            ScriptEventObject::AtlasPackEvent(AtlasPackEvent::new(multi_packer_arg(argument(
                args, 0,
            )?)?))
        }
        "ModContentLoadEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ModContentLoadEvent(ModContentLoadEvent::new())
        }
        "ClientLoadEvent" => {
            arity(args, 0)?;
            ScriptEventObject::ClientLoadEvent(ClientLoadEvent::new())
        }
        "MusicRegisterEvent" => {
            arity(args, 0)?;
            ScriptEventObject::MusicRegisterEvent(MusicRegisterEvent::new())
        }
        "FileTreeInitEvent" => {
            arity(args, 0)?;
            ScriptEventObject::FileTreeInitEvent(FileTreeInitEvent::new())
        }
        "WorldLoadEvent" => {
            arity(args, 0)?;
            ScriptEventObject::WorldLoadEvent(WorldLoadEvent::new())
        }
        "WorldLoadBeginEvent" => {
            arity(args, 0)?;
            ScriptEventObject::WorldLoadBeginEvent(WorldLoadBeginEvent::new())
        }
        "WorldLoadEndEvent" => {
            arity(args, 0)?;
            ScriptEventObject::WorldLoadEndEvent(WorldLoadEndEvent::new())
        }
        "DataPatchLoadEvent" => {
            arity(args, 1)?;
            ScriptEventObject::DataPatchLoadEvent(DataPatchLoadEvent::new(asset_seq_arg(
                argument(args, 0)?,
            )?))
        }
        "TextureStreamEvent" => {
            arity(args, 1)?;
            ScriptEventObject::TextureStreamEvent(TextureStreamEvent::new(string_value(argument(
                args, 0,
            )?)?))
        }
        "SaveLoadEvent" => {
            arity(args, 1)?;
            ScriptEventObject::SaveLoadEvent(SaveLoadEvent::new(bool_value(argument(args, 0)?)?))
        }
        "SectorLoseEvent" => {
            arity(args, 1)?;
            ScriptEventObject::SectorLoseEvent(SectorLoseEvent::new(sector_arg(argument(
                args, 0,
            )?)?))
        }
        "SectorInvasionEvent" => {
            arity(args, 1)?;
            ScriptEventObject::SectorInvasionEvent(SectorInvasionEvent::new(sector_arg(argument(
                args, 0,
            )?)?))
        }
        "LaunchItemEvent" => {
            arity(args, 1)?;
            ScriptEventObject::LaunchItemEvent(LaunchItemEvent::new(item_stack_arg(argument(
                args, 0,
            )?)?))
        }
        "SectorLaunchEvent" => {
            arity(args, 1)?;
            ScriptEventObject::SectorLaunchEvent(SectorLaunchEvent::new(sector_arg(argument(
                args, 0,
            )?)?))
        }
        "SectorLaunchLoadoutEvent" => {
            arity(args, 3)?;
            ScriptEventObject::SectorLaunchLoadoutEvent(SectorLaunchLoadoutEvent::new(
                sector_arg(argument(args, 0)?)?,
                sector_arg(argument(args, 1)?)?,
                schematic_arg(argument(args, 2)?)?,
            ))
        }
        "SchematicCreateEvent" => {
            arity(args, 1)?;
            ScriptEventObject::SchematicCreateEvent(SchematicCreateEvent::new(schematic_arg(
                argument(args, 0)?,
            )?))
        }
        "ClientPreConnectEvent" => {
            arity(args, 1)?;
            ScriptEventObject::ClientPreConnectEvent(ClientPreConnectEvent::new(host_arg(
                argument(args, 0)?,
            )?))
        }
        "ClientServerConnectEvent" => {
            arity(args, 2)?;
            ScriptEventObject::ClientServerConnectEvent(ClientServerConnectEvent::new(
                string_value(argument(args, 0)?)?,
                int_value(argument(args, 1)?)?,
            ))
        }
        "MenuOptionChooseEvent" => {
            arity(args, 3)?;
            ScriptEventObject::MenuOptionChooseEvent(MenuOptionChooseEvent::new(
                player_arg(argument(args, 0)?)?,
                int_value(argument(args, 1)?)?,
                int_value(argument(args, 2)?)?,
            ))
        }
        "MenuBuilderOptionChooseEvent" => {
            arity(args, 3)?;
            ScriptEventObject::MenuBuilderOptionChooseEvent(MenuBuilderOptionChooseEvent::new(
                player_arg(argument(args, 0)?)?,
                int_value(argument(args, 1)?)?,
                menu_result_arg(argument(args, 2)?)?,
            ))
        }
        "TextInputEvent" => {
            arity(args, 3)?;
            ScriptEventObject::TextInputEvent(TextInputEvent::new(
                player_arg(argument(args, 0)?)?,
                int_value(argument(args, 1)?)?,
                optional_arg(argument(args, 2)?, string_value)?,
            ))
        }
        "PlayerChatEvent" => {
            arity(args, 2)?;
            ScriptEventObject::PlayerChatEvent(PlayerChatEvent::new(
                player_arg(argument(args, 0)?)?,
                string_value(argument(args, 1)?)?,
            ))
        }
        "ClientChatEvent" => {
            arity(args, 1)?;
            ScriptEventObject::ClientChatEvent(ClientChatEvent::new(string_value(argument(
                args, 0,
            )?)?))
        }
        "SectorCaptureEvent" => {
            arity(args, 2)?;
            ScriptEventObject::SectorCaptureEvent(SectorCaptureEvent::new(
                sector_arg(argument(args, 0)?)?,
                bool_value(argument(args, 1)?)?,
            ))
        }
        "WithdrawEvent" => {
            arity(args, 4)?;
            ScriptEventObject::WithdrawEvent(WithdrawEvent::new(
                building_arg(argument(args, 0)?)?,
                player_arg(argument(args, 1)?)?,
                item_arg(argument(args, 2)?)?,
                int_value(argument(args, 3)?)?,
            ))
        }
        "DepositEvent" => {
            arity(args, 4)?;
            ScriptEventObject::DepositEvent(DepositEvent::new(
                building_arg(argument(args, 0)?)?,
                player_arg(argument(args, 1)?)?,
                item_arg(argument(args, 2)?)?,
                int_value(argument(args, 3)?)?,
            ))
        }
        "ConfigEvent" => {
            arity(args, 3)?;
            ScriptEventObject::ConfigEvent(ConfigEvent::new(
                building_arg(argument(args, 0)?)?,
                optional_arg(argument(args, 1)?, player_arg)?,
                config_arg(argument(args, 2)?)?,
            ))
        }
        "TapEvent" => {
            arity(args, 2)?;
            ScriptEventObject::TapEvent(TapEvent::new(
                optional_arg(argument(args, 0)?, player_arg)?,
                tile_arg(argument(args, 1)?)?,
            ))
        }
        "PickupEvent" => {
            arity(args, 2)?;
            let carrier = unit_arg(argument(args, 0)?)?;
            let (unit, build) = match argument(args, 1)? {
                HostValue::Object(HostObject::Unit(unit)) => (Some(unit.clone()), None),
                HostValue::Object(HostObject::Building(build)) => (None, Some(build.clone())),
                _ => return Err(error("Pickup/drop overload expects Unit or Building")),
            };
            ScriptEventObject::PickupEvent(PickupEvent::new(carrier, unit, build))
        }
        "PayloadDropEvent" => {
            arity(args, 2)?;
            let carrier = unit_arg(argument(args, 0)?)?;
            let (unit, build) = match argument(args, 1)? {
                HostValue::Object(HostObject::Unit(unit)) => (Some(unit.clone()), None),
                HostValue::Object(HostObject::Building(build)) => (None, Some(build.clone())),
                _ => return Err(error("Pickup/drop overload expects Unit or Building")),
            };
            ScriptEventObject::PayloadDropEvent(PayloadDropEvent::new(carrier, unit, build))
        }
        "UnitControlEvent" => {
            arity(args, 2)?;
            ScriptEventObject::UnitControlEvent(UnitControlEvent::new(
                player_arg(argument(args, 0)?)?,
                optional_arg(argument(args, 1)?, unit_arg)?,
            ))
        }
        "BuildingCommandEvent" => {
            arity(args, 3)?;
            ScriptEventObject::BuildingCommandEvent(BuildingCommandEvent::new(
                player_arg(argument(args, 0)?)?,
                building_arg(argument(args, 1)?)?,
                position_arg(argument(args, 2)?)?,
            ))
        }
        "GameOverEvent" => {
            arity(args, 1)?;
            ScriptEventObject::GameOverEvent(GameOverEvent::new(team_arg(argument(args, 0)?)?))
        }
        "BuildDamageEvent" => {
            arity(args, 0)?;
            ScriptEventObject::BuildDamageEvent(BuildDamageEvent::default())
        }
        "BulletCreateEvent" => {
            arity(args, 0)?;
            ScriptEventObject::BulletCreateEvent(BulletCreateEvent::default())
        }
        "TilePreChangeEvent" => {
            arity(args, 0)?;
            ScriptEventObject::TilePreChangeEvent(TilePreChangeEvent::default())
        }
        "TileChangeEvent" => {
            arity(args, 0)?;
            ScriptEventObject::TileChangeEvent(TileChangeEvent::default())
        }
        "BuildTeamChangeEvent" => {
            arity(args, 0)?;
            ScriptEventObject::BuildTeamChangeEvent(BuildTeamChangeEvent::default())
        }
        "CoreChangeEvent" => {
            arity(args, 1)?;
            ScriptEventObject::CoreChangeEvent(CoreChangeEvent::new(building_arg(argument(
                args, 0,
            )?)?))
        }
        "StateChangeEvent" => {
            arity(args, 2)?;
            ScriptEventObject::StateChangeEvent(StateChangeEvent::new(
                state_arg(argument(args, 0)?)?,
                state_arg(argument(args, 1)?)?,
            ))
        }
        "UnlockEvent" => {
            arity(args, 1)?;
            ScriptEventObject::UnlockEvent(UnlockEvent::new(content_arg(argument(args, 0)?)?))
        }
        "ResearchEvent" => {
            arity(args, 1)?;
            ScriptEventObject::ResearchEvent(ResearchEvent::new(content_arg(argument(args, 0)?)?))
        }
        "RulesLoadEvent" => {
            let from_save = match args.len() {
                1 => false,
                2 => bool_value(argument(args, 1)?)?,
                _ => return Err(error("RulesLoadEvent expects 1 or 2 arguments")),
            };
            ScriptEventObject::RulesLoadEvent(RulesLoadEvent::new(
                rules_arg(argument(args, 0)?)?,
                from_save,
            ))
        }
        "BlockBuildBeginEvent" => {
            arity(args, 4)?;
            ScriptEventObject::BlockBuildBeginEvent(BlockBuildBeginEvent::new(
                tile_arg(argument(args, 0)?)?,
                team_arg(argument(args, 1)?)?,
                optional_arg(argument(args, 2)?, unit_arg)?,
                bool_value(argument(args, 3)?)?,
            ))
        }
        "BlockBuildEndEvent" => {
            arity(args, 5)?;
            ScriptEventObject::BlockBuildEndEvent(BlockBuildEndEvent::new(
                tile_arg(argument(args, 0)?)?,
                team_arg(argument(args, 2)?)?,
                optional_arg(argument(args, 1)?, unit_arg)?,
                bool_value(argument(args, 3)?)?,
                config_arg(argument(args, 4)?)?,
            ))
        }
        "BuildRotateEvent" => {
            arity(args, 3)?;
            ScriptEventObject::BuildRotateEvent(BuildRotateEvent::new(
                building_arg(argument(args, 0)?)?,
                optional_arg(argument(args, 1)?, unit_arg)?,
                int_value(argument(args, 2)?)?,
            ))
        }
        "BuildSelectEvent" => {
            arity(args, 4)?;
            ScriptEventObject::BuildSelectEvent(BuildSelectEvent::new(
                tile_arg(argument(args, 0)?)?,
                team_arg(argument(args, 1)?)?,
                unit_arg(argument(args, 2)?)?,
                bool_value(argument(args, 3)?)?,
            ))
        }
        "BlockDestroyEvent" => {
            arity(args, 1)?;
            ScriptEventObject::BlockDestroyEvent(BlockDestroyEvent::new(
                crate::game::building_events::SourceTileRef::from(tile_arg(argument(args, 0)?)?),
            ))
        }
        "GeneratorPressureExplodeEvent" => {
            arity(args, 1)?;
            ScriptEventObject::GeneratorPressureExplodeEvent(GeneratorPressureExplodeEvent::new(
                building_arg(argument(args, 0)?)?,
            ))
        }
        "BuildingBulletDestroyEvent" => {
            if args.is_empty() {
                ScriptEventObject::BuildingBulletDestroyEvent(BuildingBulletDestroyEvent::default())
            } else {
                arity(args, 2)?;
                ScriptEventObject::BuildingBulletDestroyEvent(BuildingBulletDestroyEvent::new(
                    optional_arg(argument(args, 0)?, building_arg)?,
                    optional_arg(argument(args, 1)?, bullet_arg)?,
                ))
            }
        }
        "UnitDestroyEvent" => {
            arity(args, 1)?;
            ScriptEventObject::UnitDestroyEvent(UnitDestroyEvent::new(unit_arg(argument(
                args, 0,
            )?)?))
        }
        "UnitBulletDestroyEvent" => {
            if args.is_empty() {
                ScriptEventObject::UnitBulletDestroyEvent(UnitBulletDestroyEvent::default())
            } else {
                arity(args, 2)?;
                ScriptEventObject::UnitBulletDestroyEvent(UnitBulletDestroyEvent::new(
                    optional_arg(argument(args, 0)?, unit_arg)?,
                    optional_arg(argument(args, 1)?, bullet_arg)?,
                ))
            }
        }
        "UnitDamageEvent" => {
            arity(args, 0)?;
            ScriptEventObject::UnitDamageEvent(UnitDamageEvent::default())
        }
        "UnitDrownEvent" => {
            arity(args, 1)?;
            ScriptEventObject::UnitDrownEvent(UnitDrownEvent::new(unit_arg(argument(args, 0)?)?))
        }
        "UnitCreateEvent" => {
            let spawner_unit = match args.len() {
                2 => None,
                3 => optional_arg(argument(args, 2)?, unit_arg)?,
                _ => return Err(error("UnitCreateEvent expects 2 or 3 arguments")),
            };
            ScriptEventObject::UnitCreateEvent(UnitCreateEvent::new(
                unit_arg(argument(args, 0)?)?,
                optional_arg(argument(args, 1)?, building_arg)?,
                spawner_unit,
            ))
        }
        "UnitSpawnEvent" => {
            arity(args, 1)?;
            ScriptEventObject::UnitSpawnEvent(UnitSpawnEvent::new(unit_arg(argument(args, 0)?)?))
        }
        "UnitUnloadEvent" => {
            arity(args, 1)?;
            ScriptEventObject::UnitUnloadEvent(UnitUnloadEvent::new(unit_arg(argument(args, 0)?)?))
        }
        "UnitChangeEvent" => {
            arity(args, 2)?;
            ScriptEventObject::UnitChangeEvent(UnitChangeEvent::new(
                player_arg(argument(args, 0)?)?,
                optional_arg(argument(args, 1)?, unit_arg)?,
            ))
        }
        "ConnectionEvent" => {
            arity(args, 1)?;
            ScriptEventObject::ConnectionEvent(ConnectionEvent::new(net_connection_arg(argument(
                args, 0,
            )?)?))
        }
        "ConnectPacketEvent" => {
            arity(args, 2)?;
            ScriptEventObject::ConnectPacketEvent(ConnectPacketEvent::new(
                net_connection_arg(argument(args, 0)?)?,
                connect_packet_arg(argument(args, 1)?)?,
            ))
        }
        "PlayerConnectionConfirmed" => {
            arity(args, 1)?;
            ScriptEventObject::PlayerConnectionConfirmed(PlayerConnectionConfirmed::new(
                player_arg(argument(args, 0)?)?,
            ))
        }
        "PlayerJoin" => {
            arity(args, 1)?;
            ScriptEventObject::PlayerJoin(PlayerJoin::new(player_arg(argument(args, 0)?)?))
        }
        "PlayerConnect" => {
            arity(args, 1)?;
            ScriptEventObject::PlayerConnect(PlayerConnect::new(player_arg(argument(args, 0)?)?))
        }
        "PlayerLeave" => {
            arity(args, 1)?;
            ScriptEventObject::PlayerLeave(PlayerLeave::new(player_arg(argument(args, 0)?)?))
        }
        "PlayerBanEvent" => {
            arity(args, 2)?;
            ScriptEventObject::PlayerBanEvent(PlayerBanEvent::new(
                optional_arg(argument(args, 0)?, player_arg)?,
                string_value(argument(args, 1)?)?,
            ))
        }
        "PlayerUnbanEvent" => {
            arity(args, 2)?;
            ScriptEventObject::PlayerUnbanEvent(PlayerUnbanEvent::new(
                optional_arg(argument(args, 0)?, player_arg)?,
                string_value(argument(args, 1)?)?,
            ))
        }
        "PlayerIpBanEvent" => {
            arity(args, 1)?;
            ScriptEventObject::PlayerIpBanEvent(PlayerIpBanEvent::new(string_value(argument(
                args, 0,
            )?)?))
        }
        "PlayerIpUnbanEvent" => {
            arity(args, 1)?;
            ScriptEventObject::PlayerIpUnbanEvent(PlayerIpUnbanEvent::new(string_value(argument(
                args, 0,
            )?)?))
        }
        "AdminRequestEvent" => {
            arity(args, 3)?;
            ScriptEventObject::AdminRequestEvent(AdminRequestEvent::new(
                player_arg(argument(args, 0)?)?,
                optional_arg(argument(args, 1)?, player_arg)?,
                admin_action_arg(argument(args, 2)?)?,
            ))
        }
        _ => return Err(error(format!("Unknown shared event class '{class}'"))),
    })
}

const RULES_FIELDS: &[&str] = &[
    "sector",
    "bannedBlocks", "bannedUnits", "revealedBlocks", "researched",
    "objectiveFlags", "blockLimits", "tags",
    "allowEditRules",
    "infiniteResources",
    "coreBuildAndConfig",
    "waveTimer",
    "waveSending",
    "waves",
    "airUseSpawns",
    "wavesSpawnAtCores",
    "pvp",
    "pvpAutoPause",
    "pauseDisabled",
    "waitEnemies",
    "attackMode",
    "editor",
    "derelictRepair",
    "canGameOver",
    "coreCapture",
    "reactorExplosions",
    "possessionAllowed",
    "schematicsAllowed",
    "damageExplosions",
    "fire",
    "randomWaveAi",
    "unitPayloadUpdate",
    "unitPayloadsExplode",
    "unitCapVariable",
    "hideSpawns",
    "solarMultiplier",
    "unitBuildSpeedMultiplier",
    "unitCostMultiplier",
    "unitDamageMultiplier",
    "unitHealthMultiplier",
    "unitCrashDamageMultiplier",
    "unitMineSpeedMultiplier",
    "unitFactoryActivationDelay",
    "ghostBlocks",
    "showOtherTeamPings",
    "logicUnitControl",
    "logicUnitBuild",
    "logicUnitDeconstruct",
    "worldProcessorPlayerLink",
    "allowEditWorldProcessors",
    "disableWorldProcessors",
    "blockHealthMultiplier",
    "blockDamageMultiplier",
    "buildCostMultiplier",
    "buildSpeedMultiplier",
    "deconstructRefundMultiplier",
    "objectiveTimerMultiplier",
    "enemyCoreBuildRadius",
    "polygonCoreProtection",
    "placeRangeCheck",
    "cleanupDeadTeams",
    "onlyDepositCore",
    "allowCoreUnloaders",
    "itemDepositCooldown",
    "coreDestroyClear",
    "hideBannedBlocks",
    "allowEnvironmentDeconstruct",
    "instantBuild",
    "blockWhitelist",
    "unitWhitelist",
    "dropZoneRadius",
    "waveSpacing",
    "initialWaveSpacing",
    "winWave",
    "unitCap",
    "disableUnitCap",
    "dragMultiplier",
    "env",
    "alwaysPlayMusic",
    "disableMusic",
    "musicVolume",
    "fog",
    "staticFog",
    "lighting",
    "unitLight",
    "defaultTeam",
    "waveTeam",
    "modeName",
    "mission",
    "coreIncinerates",
    "borderDarkness",
    "limitMapArea",
    "limitX",
    "limitY",
    "limitWidth",
    "limitHeight",
    "disableOutsideArea",
    "customBackgroundCallback",
    "backgroundTexture",
    "backgroundSpeed",
    "backgroundScl",
    "backgroundOffsetX",
    "backgroundOffsetY",
    "allowLogicData",
];
fn rules_get(rules: &crate::game::Rules, name: &str) -> Result<HostValue, HostError> {
    if let Some(value) = super::console_rule_children::from_rules_field(rules, name) {
        return Ok(object(HostObject::RuleCollection(value)));
    }
    Ok(match name {
        "allowEditRules" => HostValue::Bool(rules.allow_edit_rules),
        "infiniteResources" => HostValue::Bool(rules.infinite_resources),
        "coreBuildAndConfig" => HostValue::Bool(rules.core_build_and_config),
        "waveTimer" => HostValue::Bool(rules.wave_timer),
        "waveSending" => HostValue::Bool(rules.wave_sending),
        "waves" => HostValue::Bool(rules.waves),
        "airUseSpawns" => HostValue::Bool(rules.air_use_spawns),
        "wavesSpawnAtCores" => HostValue::Bool(rules.waves_spawn_at_cores),
        "pvp" => HostValue::Bool(rules.pvp),
        "pvpAutoPause" => HostValue::Bool(rules.pvp_auto_pause),
        "pauseDisabled" => HostValue::Bool(rules.pause_disabled),
        "waitEnemies" => HostValue::Bool(rules.wait_enemies),
        "attackMode" => HostValue::Bool(rules.attack_mode),
        "editor" => HostValue::Bool(rules.editor),
        "derelictRepair" => HostValue::Bool(rules.derelict_repair),
        "canGameOver" => HostValue::Bool(rules.can_game_over),
        "coreCapture" => HostValue::Bool(rules.core_capture),
        "reactorExplosions" => HostValue::Bool(rules.reactor_explosions),
        "possessionAllowed" => HostValue::Bool(rules.possession_allowed),
        "schematicsAllowed" => HostValue::Bool(rules.schematics_allowed),
        "damageExplosions" => HostValue::Bool(rules.damage_explosions),
        "fire" => HostValue::Bool(rules.fire),
        "randomWaveAi" => HostValue::Bool(rules.random_wave_ai),
        "unitPayloadUpdate" => HostValue::Bool(rules.unit_payload_update),
        "unitPayloadsExplode" => HostValue::Bool(rules.unit_payloads_explode),
        "unitCapVariable" => HostValue::Bool(rules.unit_cap_variable),
        "hideSpawns" => HostValue::Bool(rules.hide_spawns),
        "solarMultiplier" => HostValue::Number(rules.solar_multiplier as f64),
        "unitBuildSpeedMultiplier" => HostValue::Number(rules.unit_build_speed_multiplier as f64),
        "unitCostMultiplier" => HostValue::Number(rules.unit_cost_multiplier as f64),
        "unitDamageMultiplier" => HostValue::Number(rules.unit_damage_multiplier as f64),
        "unitHealthMultiplier" => HostValue::Number(rules.unit_health_multiplier as f64),
        "unitCrashDamageMultiplier" => HostValue::Number(rules.unit_crash_damage_multiplier as f64),
        "unitMineSpeedMultiplier" => HostValue::Number(rules.unit_mine_speed_multiplier as f64),
        "unitFactoryActivationDelay" => {
            HostValue::Number(rules.unit_factory_activation_delay as f64)
        }
        "ghostBlocks" => HostValue::Bool(rules.ghost_blocks),
        "showOtherTeamPings" => HostValue::Bool(rules.show_other_team_pings),
        "logicUnitControl" => HostValue::Bool(rules.logic_unit_control),
        "logicUnitBuild" => HostValue::Bool(rules.logic_unit_build),
        "logicUnitDeconstruct" => HostValue::Bool(rules.logic_unit_deconstruct),
        "worldProcessorPlayerLink" => HostValue::Bool(rules.world_processor_player_link),
        "allowEditWorldProcessors" => HostValue::Bool(rules.allow_edit_world_processors),
        "disableWorldProcessors" => HostValue::Bool(rules.disable_world_processors),
        "blockHealthMultiplier" => HostValue::Number(rules.block_health_multiplier as f64),
        "blockDamageMultiplier" => HostValue::Number(rules.block_damage_multiplier as f64),
        "buildCostMultiplier" => HostValue::Number(rules.build_cost_multiplier as f64),
        "buildSpeedMultiplier" => HostValue::Number(rules.build_speed_multiplier as f64),
        "deconstructRefundMultiplier" => {
            HostValue::Number(rules.deconstruct_refund_multiplier as f64)
        }
        "objectiveTimerMultiplier" => HostValue::Number(rules.objective_timer_multiplier as f64),
        "enemyCoreBuildRadius" => HostValue::Number(rules.enemy_core_build_radius as f64),
        "polygonCoreProtection" => HostValue::Bool(rules.polygon_core_protection),
        "placeRangeCheck" => HostValue::Bool(rules.place_range_check),
        "cleanupDeadTeams" => HostValue::Bool(rules.cleanup_dead_teams),
        "onlyDepositCore" => HostValue::Bool(rules.only_deposit_core),
        "allowCoreUnloaders" => HostValue::Bool(rules.allow_core_unloaders),
        "itemDepositCooldown" => HostValue::Number(rules.item_deposit_cooldown as f64),
        "coreDestroyClear" => HostValue::Bool(rules.core_destroy_clear),
        "hideBannedBlocks" => HostValue::Bool(rules.hide_banned_blocks),
        "allowEnvironmentDeconstruct" => HostValue::Bool(rules.allow_environment_deconstruct),
        "instantBuild" => HostValue::Bool(rules.instant_build),
        "blockWhitelist" => HostValue::Bool(rules.block_whitelist),
        "unitWhitelist" => HostValue::Bool(rules.unit_whitelist),
        "dropZoneRadius" => HostValue::Number(rules.drop_zone_radius as f64),
        "waveSpacing" => HostValue::Number(rules.wave_spacing as f64),
        "initialWaveSpacing" => HostValue::Number(rules.initial_wave_spacing as f64),
        "winWave" => number_value(rules.win_wave),
        "unitCap" => number_value(rules.unit_cap),
        "disableUnitCap" => HostValue::Bool(rules.disable_unit_cap),
        "dragMultiplier" => HostValue::Number(rules.drag_multiplier as f64),
        "env" => number_value(rules.env),
        "alwaysPlayMusic" => HostValue::Bool(rules.always_play_music),
        "disableMusic" => HostValue::Bool(rules.disable_music),
        "musicVolume" => HostValue::Number(rules.music_volume as f64),
        "fog" => HostValue::Bool(rules.fog),
        "staticFog" => HostValue::Bool(rules.static_fog),
        "lighting" => HostValue::Bool(rules.lighting),
        "unitLight" => HostValue::Bool(rules.unit_light),
        "defaultTeam" => object(HostObject::Team(rules.default_team)),
        "waveTeam" => object(HostObject::Team(rules.wave_team)),
        "modeName" => optional_value(rules.mode_name.clone(), HostValue::String),
        "mission" => optional_value(rules.mission.clone(), HostValue::String),
        "coreIncinerates" => HostValue::Bool(rules.core_incinerates),
        "borderDarkness" => HostValue::Bool(rules.border_darkness),
        "limitMapArea" => HostValue::Bool(rules.limit_map_area),
        "limitX" => number_value(rules.limit_x),
        "limitY" => number_value(rules.limit_y),
        "limitWidth" => number_value(rules.limit_width),
        "limitHeight" => number_value(rules.limit_height),
        "disableOutsideArea" => HostValue::Bool(rules.disable_outside_area),
        "customBackgroundCallback" => {
            optional_value(rules.custom_background_callback.clone(), HostValue::String)
        }
        "backgroundTexture" => optional_value(rules.background_texture.clone(), HostValue::String),
        "backgroundSpeed" => HostValue::Number(rules.background_speed as f64),
        "backgroundScl" => HostValue::Number(rules.background_scl as f64),
        "backgroundOffsetX" => HostValue::Number(rules.background_offset_x as f64),
        "backgroundOffsetY" => HostValue::Number(rules.background_offset_y as f64),
        "allowLogicData" => HostValue::Bool(rules.allow_logic_data),
        _ => return Err(error(format!("Rules has no field '{name}'"))),
    })
}
fn rules_set(
    rules: &mut crate::game::Rules,
    name: &str,
    value: &HostValue,
) -> Result<(), HostError> {
    if super::console_rule_children::set_rules_field(rules, name, value)? {
        return Ok(());
    }
    match name {
        "allowEditRules" => rules.allow_edit_rules = bool_value(value)?,
        "infiniteResources" => rules.infinite_resources = bool_value(value)?,
        "coreBuildAndConfig" => rules.core_build_and_config = bool_value(value)?,
        "waveTimer" => rules.wave_timer = bool_value(value)?,
        "waveSending" => rules.wave_sending = bool_value(value)?,
        "waves" => rules.waves = bool_value(value)?,
        "airUseSpawns" => rules.air_use_spawns = bool_value(value)?,
        "wavesSpawnAtCores" => rules.waves_spawn_at_cores = bool_value(value)?,
        "pvp" => rules.pvp = bool_value(value)?,
        "pvpAutoPause" => rules.pvp_auto_pause = bool_value(value)?,
        "pauseDisabled" => rules.pause_disabled = bool_value(value)?,
        "waitEnemies" => rules.wait_enemies = bool_value(value)?,
        "attackMode" => rules.attack_mode = bool_value(value)?,
        "editor" => rules.editor = bool_value(value)?,
        "derelictRepair" => rules.derelict_repair = bool_value(value)?,
        "canGameOver" => rules.can_game_over = bool_value(value)?,
        "coreCapture" => rules.core_capture = bool_value(value)?,
        "reactorExplosions" => rules.reactor_explosions = bool_value(value)?,
        "possessionAllowed" => rules.possession_allowed = bool_value(value)?,
        "schematicsAllowed" => rules.schematics_allowed = bool_value(value)?,
        "damageExplosions" => rules.damage_explosions = bool_value(value)?,
        "fire" => rules.fire = bool_value(value)?,
        "randomWaveAi" => rules.random_wave_ai = bool_value(value)?,
        "unitPayloadUpdate" => rules.unit_payload_update = bool_value(value)?,
        "unitPayloadsExplode" => rules.unit_payloads_explode = bool_value(value)?,
        "unitCapVariable" => rules.unit_cap_variable = bool_value(value)?,
        "hideSpawns" => rules.hide_spawns = bool_value(value)?,
        "solarMultiplier" => rules.solar_multiplier = float_arg(value)?,
        "unitBuildSpeedMultiplier" => rules.unit_build_speed_multiplier = float_arg(value)?,
        "unitCostMultiplier" => rules.unit_cost_multiplier = float_arg(value)?,
        "unitDamageMultiplier" => rules.unit_damage_multiplier = float_arg(value)?,
        "unitHealthMultiplier" => rules.unit_health_multiplier = float_arg(value)?,
        "unitCrashDamageMultiplier" => rules.unit_crash_damage_multiplier = float_arg(value)?,
        "unitMineSpeedMultiplier" => rules.unit_mine_speed_multiplier = float_arg(value)?,
        "unitFactoryActivationDelay" => rules.unit_factory_activation_delay = float_arg(value)?,
        "ghostBlocks" => rules.ghost_blocks = bool_value(value)?,
        "showOtherTeamPings" => rules.show_other_team_pings = bool_value(value)?,
        "logicUnitControl" => rules.logic_unit_control = bool_value(value)?,
        "logicUnitBuild" => rules.logic_unit_build = bool_value(value)?,
        "logicUnitDeconstruct" => rules.logic_unit_deconstruct = bool_value(value)?,
        "worldProcessorPlayerLink" => rules.world_processor_player_link = bool_value(value)?,
        "allowEditWorldProcessors" => rules.allow_edit_world_processors = bool_value(value)?,
        "disableWorldProcessors" => rules.disable_world_processors = bool_value(value)?,
        "blockHealthMultiplier" => rules.block_health_multiplier = float_arg(value)?,
        "blockDamageMultiplier" => rules.block_damage_multiplier = float_arg(value)?,
        "buildCostMultiplier" => rules.build_cost_multiplier = float_arg(value)?,
        "buildSpeedMultiplier" => rules.build_speed_multiplier = float_arg(value)?,
        "deconstructRefundMultiplier" => rules.deconstruct_refund_multiplier = float_arg(value)?,
        "objectiveTimerMultiplier" => rules.objective_timer_multiplier = float_arg(value)?,
        "enemyCoreBuildRadius" => rules.enemy_core_build_radius = float_arg(value)?,
        "polygonCoreProtection" => rules.polygon_core_protection = bool_value(value)?,
        "placeRangeCheck" => rules.place_range_check = bool_value(value)?,
        "cleanupDeadTeams" => rules.cleanup_dead_teams = bool_value(value)?,
        "onlyDepositCore" => rules.only_deposit_core = bool_value(value)?,
        "allowCoreUnloaders" => rules.allow_core_unloaders = bool_value(value)?,
        "itemDepositCooldown" => rules.item_deposit_cooldown = float_arg(value)?,
        "coreDestroyClear" => rules.core_destroy_clear = bool_value(value)?,
        "hideBannedBlocks" => rules.hide_banned_blocks = bool_value(value)?,
        "allowEnvironmentDeconstruct" => rules.allow_environment_deconstruct = bool_value(value)?,
        "instantBuild" => rules.instant_build = bool_value(value)?,
        "blockWhitelist" => rules.block_whitelist = bool_value(value)?,
        "unitWhitelist" => rules.unit_whitelist = bool_value(value)?,
        "dropZoneRadius" => rules.drop_zone_radius = float_arg(value)?,
        "waveSpacing" => rules.wave_spacing = float_arg(value)?,
        "initialWaveSpacing" => rules.initial_wave_spacing = float_arg(value)?,
        "winWave" => rules.win_wave = int_value(value)?,
        "unitCap" => rules.unit_cap = int_value(value)?,
        "disableUnitCap" => rules.disable_unit_cap = bool_value(value)?,
        "dragMultiplier" => rules.drag_multiplier = float_arg(value)?,
        "env" => rules.env = int_value(value)?,
        "alwaysPlayMusic" => rules.always_play_music = bool_value(value)?,
        "disableMusic" => rules.disable_music = bool_value(value)?,
        "musicVolume" => rules.music_volume = float_arg(value)?,
        "fog" => rules.fog = bool_value(value)?,
        "staticFog" => rules.static_fog = bool_value(value)?,
        "lighting" => rules.lighting = bool_value(value)?,
        "unitLight" => rules.unit_light = bool_value(value)?,
        "defaultTeam" => rules.default_team = team_arg(value)?,
        "waveTeam" => rules.wave_team = team_arg(value)?,
        "modeName" => rules.mode_name = optional_arg(value, string_value)?,
        "mission" => rules.mission = optional_arg(value, string_value)?,
        "coreIncinerates" => rules.core_incinerates = bool_value(value)?,
        "borderDarkness" => rules.border_darkness = bool_value(value)?,
        "limitMapArea" => rules.limit_map_area = bool_value(value)?,
        "limitX" => rules.limit_x = int_value(value)?,
        "limitY" => rules.limit_y = int_value(value)?,
        "limitWidth" => rules.limit_width = int_value(value)?,
        "limitHeight" => rules.limit_height = int_value(value)?,
        "disableOutsideArea" => rules.disable_outside_area = bool_value(value)?,
        "customBackgroundCallback" => {
            rules.custom_background_callback = optional_arg(value, string_value)?
        }
        "backgroundTexture" => rules.background_texture = optional_arg(value, string_value)?,
        "backgroundSpeed" => rules.background_speed = float_arg(value)?,
        "backgroundScl" => rules.background_scl = float_arg(value)?,
        "backgroundOffsetX" => rules.background_offset_x = float_arg(value)?,
        "backgroundOffsetY" => rules.background_offset_y = float_arg(value)?,
        "allowLogicData" => rules.allow_logic_data = bool_value(value)?,
        _ => return Err(error(format!("Rules has no field '{name}'"))),
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub enum ConfigurationObject {
    UnitBox(crate::io::type_io::ObjectValueRef<crate::EntityId>),
    IntSeq(crate::io::type_io::ObjectArrayRef<i32>),
    Ints(crate::io::type_io::ObjectArrayRef<i32>),
    Bytes(crate::io::type_io::ObjectArrayRef<u8>),
    Booleans(crate::io::type_io::ObjectArrayRef<bool>),
    Objects(crate::io::type_io::ObjectArrayRef<crate::io::type_io::Object>),
    Point2(crate::io::type_io::ObjectValueRef<crate::arc::math::geom::Point2>),
    Vec2(crate::io::type_io::ObjectValueRef<crate::arc::math::Vec2>),
    Point2Array(
        crate::io::type_io::ObjectArrayRef<
            crate::io::type_io::ObjectValueRef<crate::arc::math::geom::Point2>,
        >,
    ),
    Vec2Array(
        crate::io::type_io::ObjectArrayRef<
            crate::io::type_io::ObjectValueRef<crate::arc::math::Vec2>,
        >,
    ),
}
impl ConfigurationObject {
    fn allocation_id(&self) -> usize {
        match self {
            Self::UnitBox(v) => v.allocation_id(),
            Self::IntSeq(v) | Self::Ints(v) => v.allocation_id(),
            Self::Bytes(v) => v.allocation_id(),
            Self::Booleans(v) => v.allocation_id(),
            Self::Objects(v) => v.allocation_id(),
            Self::Point2(v) => v.allocation_id(),
            Self::Vec2(v) => v.allocation_id(),
            Self::Point2Array(v) => v.allocation_id(),
            Self::Vec2Array(v) => v.allocation_id(),
        }
    }
    fn class_name(&self) -> &'static str {
        match self {
            Self::UnitBox(_) => "mindustry.io.TypeIO$UnitBox",
            Self::IntSeq(_) => "arc.struct.IntSeq",
            Self::Ints(_) => "int[]",
            Self::Bytes(_) => "byte[]",
            Self::Booleans(_) => "boolean[]",
            Self::Objects(_) => "java.lang.Object[]",
            Self::Point2(_) => "arc.math.geom.Point2",
            Self::Vec2(_) => "arc.math.geom.Vec2",
            Self::Point2Array(_) => "arc.math.geom.Point2[]",
            Self::Vec2Array(_) => "arc.math.geom.Vec2[]",
        }
    }
    fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::UnitBox(_) => &["id"],
            Self::Point2(_) | Self::Vec2(_) => &["x", "y"],
            Self::IntSeq(_) => &["size"],
            _ => &["length"],
        }
    }
    fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::UnitBox(_) => &["unbox"],
            Self::Point2(_) => &["set", "add", "sub", "rotate", "pack", "cpy"],
            Self::Vec2(_) => &["set", "add", "sub", "scl", "len", "len2", "cpy"],
            Self::IntSeq(_) => &["get", "set", "add", "clear", "isEmpty"],
            _ => &["get", "set"],
        }
    }
    fn to_object(&self) -> crate::io::type_io::Object {
        use crate::io::type_io::Object;
        match self {
            Self::UnitBox(v) => Object::UnitBox(v.clone()),
            Self::IntSeq(v) => Object::IntSeq(v.clone()),
            Self::Ints(v) => Object::Ints(v.clone()),
            Self::Bytes(v) => Object::Bytes(v.clone()),
            Self::Booleans(v) => Object::Booleans(v.clone()),
            Self::Objects(v) => Object::Objects(v.clone()),
            Self::Point2(v) => Object::Point2(v.clone()),
            Self::Vec2(v) => Object::Vec2(v.clone()),
            Self::Point2Array(v) => Object::Point2Array(v.clone()),
            Self::Vec2Array(v) => Object::Vec2Array(v.clone()),
        }
    }
    fn array_length(&self) -> Result<usize, HostError> {
        Ok(match self {
            Self::IntSeq(v) | Self::Ints(v) => v.len(),
            Self::Bytes(v) => v.len(),
            Self::Booleans(v) => v.len(),
            Self::Objects(v) => v.len(),
            Self::Point2Array(v) => v.len(),
            Self::Vec2Array(v) => v.len(),
            _ => return Err(error("Expected a configuration array or IntSeq")),
        })
    }
    fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match (self, name) {
            (Self::UnitBox(v), "id") => Ok(number_value(*v.borrow())),
            (Self::Point2(v), "x") => Ok(number_value(v.borrow().x)),
            (Self::Point2(v), "y") => Ok(number_value(v.borrow().y)),
            (Self::Vec2(v), "x") => Ok(HostValue::Number(v.borrow().x as f64)),
            (Self::Vec2(v), "y") => Ok(HostValue::Number(v.borrow().y as f64)),
            (Self::IntSeq(v), "size") => Ok(HostValue::Number(v.len() as f64)),
            (_, "length") if !matches!(self, Self::IntSeq(_)) => {
                Ok(HostValue::Number(self.array_length()? as f64))
            }
            _ => Err(error(format!(
                "{} has no field '{name}'",
                self.class_name()
            ))),
        }
    }
    fn set(&self, name: &str, value: &HostValue) -> Result<(), HostError> {
        match (self, name) {
            (Self::UnitBox(v), "id") => *v.borrow_mut() = int_value(value)?,
            (Self::Point2(v), "x") => v.borrow_mut().x = int_value(value)?,
            (Self::Point2(v), "y") => v.borrow_mut().y = int_value(value)?,
            (Self::Vec2(v), "x") => v.borrow_mut().x = float_arg(value)?,
            (Self::Vec2(v), "y") => v.borrow_mut().y = float_arg(value)?,
            _ => {
                return Err(error(format!(
                    "{}.{name} is final or unknown",
                    self.class_name()
                )));
            }
        }
        Ok(())
    }
    fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        use crate::io::type_io::{Object, ObjectValueRef};
        if let Self::Point2(point) = self {
            match name {
                "pack" => {
                    arity(args, 0)?;
                    return Ok(number_value(point.borrow().packed()));
                }
                "cpy" => {
                    arity(args, 0)?;
                    return config_value(&Object::Point2(ObjectValueRef::from(*point.borrow())));
                }
                "rotate" => {
                    arity(args, 1)?;
                    point.borrow_mut().rotate(int_value(&args[0])?);
                }
                "set" | "add" | "sub" => {
                    let (x, y) = match args.len() {
                        1 => {
                            let Object::Point2(other) = config_arg(&args[0])? else {
                                return Err(error("Expected Point2"));
                            };
                            let other = other.borrow();
                            (other.x, other.y)
                        }
                        2 => (int_value(&args[0])?, int_value(&args[1])?),
                        _ => return Err(error("Point2 operation expects Point2 or x,y")),
                    };
                    let mut point = point.borrow_mut();
                    match name {
                        "set" => {
                            point.set(x, y);
                        }
                        "add" => {
                            point.add_xy(x, y);
                        }
                        "sub" => {
                            point.sub_xy(x, y);
                        }
                        _ => unreachable!(),
                    }
                }
                _ => return Err(error(format!("Point2 has no method '{name}'"))),
            }
            return Ok(event_field(EventFieldObject::Configuration(self.clone())));
        }
        if let Self::Vec2(vector) = self {
            match name {
                "len" => {
                    arity(args, 0)?;
                    return Ok(HostValue::Number(vector.borrow().len() as f64));
                }
                "len2" => {
                    arity(args, 0)?;
                    return Ok(HostValue::Number(vector.borrow().len2() as f64));
                }
                "cpy" => {
                    arity(args, 0)?;
                    return config_value(&Object::Vec2(ObjectValueRef::from(*vector.borrow())));
                }
                "scl" => {
                    arity(args, 1)?;
                    vector.borrow_mut().scl(float_arg(&args[0])?);
                }
                "set" | "add" | "sub" => {
                    let (x, y) = match args.len() {
                        1 => {
                            let Object::Vec2(other) = config_arg(&args[0])? else {
                                return Err(error("Expected Vec2"));
                            };
                            let other = other.borrow();
                            (other.x, other.y)
                        }
                        2 => (float_arg(&args[0])?, float_arg(&args[1])?),
                        _ => return Err(error("Vec2 operation expects Vec2 or x,y")),
                    };
                    let mut vector = vector.borrow_mut();
                    match name {
                        "set" => {
                            vector.set(x, y);
                        }
                        "add" => {
                            vector.add_xy(x, y);
                        }
                        "sub" => {
                            vector.sub_xy(x, y);
                        }
                        _ => unreachable!(),
                    }
                }
                _ => return Err(error(format!("Vec2 has no method '{name}'"))),
            }
            return Ok(event_field(EventFieldObject::Configuration(self.clone())));
        }
        if let Self::IntSeq(values) = self {
            match name {
                "add" => {
                    arity(args, 1)?;
                    values.borrow_mut().push(int_value(&args[0])?);
                    return Ok(HostValue::Undefined);
                }
                "clear" => {
                    arity(args, 0)?;
                    values.borrow_mut().clear();
                    return Ok(HostValue::Undefined);
                }
                "isEmpty" => {
                    arity(args, 0)?;
                    return Ok(HostValue::Bool(values.is_empty()));
                }
                _ => {}
            }
        }
        match name {
            "get" => {
                arity(args, 1)?;
                let index = asset_seq_index(&args[0], self.array_length()?)?;
                Ok(match self {
                    Self::IntSeq(v) | Self::Ints(v) => number_value(v.borrow()[index]),
                    Self::Bytes(v) => number_value(v.borrow()[index] as i8 as i32),
                    Self::Booleans(v) => HostValue::Bool(v.borrow()[index]),
                    Self::Objects(v) => config_value(&v.borrow()[index])?,
                    Self::Point2Array(v) => {
                        config_value(&Object::Point2(v.borrow()[index].clone()))?
                    }
                    Self::Vec2Array(v) => config_value(&Object::Vec2(v.borrow()[index].clone()))?,
                    Self::UnitBox(_) | Self::Point2(_) | Self::Vec2(_) => unreachable!(),
                })
            }
            "set" => {
                arity(args, 2)?;
                let index = asset_seq_index(&args[0], self.array_length()?)?;
                match self {
                    Self::IntSeq(v) | Self::Ints(v) => v.borrow_mut()[index] = int_value(&args[1])?,
                    Self::Bytes(v) => {
                        v.borrow_mut()[index] = i8::try_from(int_value(&args[1])?)
                            .map_err(|_| error("Byte value is outside -128..127"))?
                            as u8
                    }
                    Self::Booleans(v) => v.borrow_mut()[index] = bool_value(&args[1])?,
                    Self::Objects(v) => v.borrow_mut()[index] = config_arg(&args[1])?,
                    Self::Point2Array(v) => {
                        let Object::Point2(point) = config_arg(&args[1])? else {
                            return Err(error("Expected Point2"));
                        };
                        v.borrow_mut()[index] = point;
                    }
                    Self::Vec2Array(v) => {
                        let Object::Vec2(vector) = config_arg(&args[1])? else {
                            return Err(error("Expected Vec2"));
                        };
                        v.borrow_mut()[index] = vector;
                    }
                    Self::UnitBox(_) | Self::Point2(_) | Self::Vec2(_) => unreachable!(),
                }
                Ok(HostValue::Undefined)
            }
            _ => Err(error(format!(
                "{} has no method '{name}'",
                self.class_name()
            ))),
        }
    }
    fn display_string(&self) -> String {
        use crate::arc::util::floating_decimal::float_to_java_string;
        let array_class = match self {
            Self::UnitBox(v) => return format!("UnitBox{{id={}}}", *v.borrow()),
            Self::Point2(v) => return v.borrow().to_string(),
            Self::Vec2(v) => {
                let v = v.borrow();
                return format!(
                    "({},{})",
                    float_to_java_string(v.x),
                    float_to_java_string(v.y)
                );
            }
            Self::IntSeq(v) => {
                return format!(
                    "[{}]",
                    v.borrow()
                        .iter()
                        .map(i32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            Self::Ints(_) => "[I",
            Self::Bytes(_) => "[B",
            Self::Booleans(_) => "[Z",
            Self::Objects(_) => "[Ljava.lang.Object;",
            Self::Point2Array(_) => "[Larc.math.geom.Point2;",
            Self::Vec2Array(_) => "[Larc.math.geom.Vec2;",
        };
        format!("{array_class}@{:x}", self.allocation_id() as u32)
    }
}

const NET_CONNECTION_FIELDS: &[&str] = &[
    "address",
    "uuid",
    "usid",
    "mobile",
    "modclient",
    "kicked",
    "connectTime",
    "lastReceivedClientSnapshot",
    "lastReceivedClientTime",
    "hasConnected",
    "hasBegunConnecting",
    "determiningAssets",
    "receivingAssets",
    "hasDisconnected",
    "viewWidth",
    "viewHeight",
    "viewX",
    "viewY",
];
fn net_connection_get(
    value: &crate::net::net_connection::NetConnection,
    name: &str,
) -> Result<HostValue, HostError> {
    Ok(match name {
        "address" => HostValue::String(value.address.clone()),
        "uuid" => HostValue::String(value.uuid.clone()),
        "usid" => HostValue::String(value.usid.clone()),
        "mobile" => HostValue::Bool(value.mobile),
        "modclient" => HostValue::Bool(value.modclient),
        "kicked" => HostValue::Bool(value.kicked),
        "connectTime" => HostValue::Number(value.connect_time as f64),
        "lastReceivedClientSnapshot" => number_value(value.last_received_client_snapshot),
        "lastReceivedClientTime" => HostValue::Number(value.last_received_client_time as f64),
        "hasConnected" => HostValue::Bool(value.has_connected),
        "hasBegunConnecting" => HostValue::Bool(value.has_begun_connecting),
        "determiningAssets" => HostValue::Bool(value.determining_assets),
        "receivingAssets" => HostValue::Bool(value.receiving_assets),
        "hasDisconnected" => HostValue::Bool(value.has_disconnected),
        "viewWidth" => HostValue::Number(value.view_width as f64),
        "viewHeight" => HostValue::Number(value.view_height as f64),
        "viewX" => HostValue::Number(value.view_x as f64),
        "viewY" => HostValue::Number(value.view_y as f64),
        _ => return Err(error(format!("NetConnection has no field '{name}'"))),
    })
}
fn net_connection_set(
    body: &mut crate::net::net_connection::NetConnection,
    name: &str,
    value: &HostValue,
) -> Result<(), HostError> {
    match name {
        "uuid" => body.uuid = string_value(value)?,
        "usid" => body.usid = string_value(value)?,
        "mobile" => body.mobile = bool_value(value)?,
        "modclient" => body.modclient = bool_value(value)?,
        "kicked" => body.kicked = bool_value(value)?,
        "connectTime" => body.connect_time = long_arg(value)?,
        "lastReceivedClientSnapshot" => body.last_received_client_snapshot = int_value(value)?,
        "lastReceivedClientTime" => body.last_received_client_time = long_arg(value)?,
        "hasConnected" => body.has_connected = bool_value(value)?,
        "hasBegunConnecting" => body.has_begun_connecting = bool_value(value)?,
        "determiningAssets" => body.determining_assets = bool_value(value)?,
        "receivingAssets" => body.receiving_assets = bool_value(value)?,
        "hasDisconnected" => body.has_disconnected = bool_value(value)?,
        "viewWidth" => body.view_width = float_arg(value)?,
        "viewHeight" => body.view_height = float_arg(value)?,
        "viewX" => body.view_x = float_arg(value)?,
        "viewY" => body.view_y = float_arg(value)?,
        _ => return Err(error(format!("NetConnection.{name} is final or unknown"))),
    }
    Ok(())
}

const CONNECT_PACKET_FIELDS: &[&str] = &[
    "version",
    "versionType",
    "name",
    "locale",
    "uuid",
    "usid",
    "mobile",
    "color",
];
fn connect_packet_get(
    value: &crate::net::packets::ConnectPacket,
    name: &str,
) -> Result<HostValue, HostError> {
    Ok(match name {
        "version" => number_value(value.version),
        "versionType" => optional_value(value.version_type.clone(), HostValue::String),
        "name" => optional_value(value.name.clone(), HostValue::String),
        "locale" => optional_value(value.locale.clone(), HostValue::String),
        "uuid" => HostValue::String(value.uuid.clone()),
        "usid" => optional_value(value.usid.clone(), HostValue::String),
        "mobile" => HostValue::Bool(value.mobile),
        "color" => number_value(value.color),
        _ => return Err(error(format!("ConnectPacket has no field '{name}'"))),
    })
}
fn connect_packet_set(
    body: &mut crate::net::packets::ConnectPacket,
    name: &str,
    value: &HostValue,
) -> Result<(), HostError> {
    match name {
        "version" => body.version = int_value(value)?,
        "versionType" => body.version_type = optional_arg(value, string_value)?,
        "name" => body.name = optional_arg(value, string_value)?,
        "locale" => body.locale = optional_arg(value, string_value)?,
        "uuid" => body.uuid = string_value(value)?,
        "usid" => body.usid = optional_arg(value, string_value)?,
        "mobile" => body.mobile = bool_value(value)?,
        "color" => body.color = int_value(value)?,
        _ => return Err(error(format!("ConnectPacket.{name} is final or unknown"))),
    }
    Ok(())
}
