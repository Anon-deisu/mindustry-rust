// Source: core/src/mindustry/ui/Menus.java (menu, followUpMenu, hideFollowUpMenu, textInput)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
//! Direct Menus calls present locally. Generated Call variants only send from a
//! server; their source annotations deliberately have no local invocation.
use super::{
    console_event_objects::EventFieldObject,
    console_host::{HostObject, boolean, error, number, string},
    script_host::{HostError, HostValue},
};
use crate::{
    io::type_io,
    net::{Net, net_connection::NetConnectionRef, rpc::RpcPacket, rpc_schema::RpcId},
    ui::menus::Menus,
};

pub(super) const METHODS: &[&str] = &["menu", "followUpMenu", "hideFollowUpMenu", "textInput"];

type MenuOptions = Option<Vec<Option<Vec<Option<String>>>>>;

enum Request {
    Menu {
        id: i32,
        title: Option<String>,
        message: Option<String>,
        options: MenuOptions,
        follow_up: bool,
    },
    Hide(i32),
    Text {
        id: i32,
        title: Option<String>,
        message: Option<String>,
        length: i32,
        default: Option<String>,
        numeric: bool,
        // The two source overloads have distinct packet IDs.
        allow_empty: Option<bool>,
    },
}

enum Target {
    All,
    One(Option<NetConnectionRef>),
}

fn nullable_string(value: &HostValue) -> Result<Option<String>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        _ => Ok(Some(string(value)?.to_owned())),
    }
}

fn menu_options(value: &HostValue) -> Result<MenuOptions, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Array(rows) => rows.iter().map(|row| match row {
            HostValue::Null => Ok(None),
            HostValue::Array(values) => values.iter().map(nullable_string)
                .collect::<Result<Vec<_>, _>>().map(Some),
            _ => Err(error("Expected String[] or null in menu options")),
        }).collect::<Result<Vec<_>, _>>().map(Some),
        _ => Err(error("Expected String[][] or null for menu options")),
    }
}

fn nonnull_rows(rows: Vec<Option<Vec<Option<String>>>>) -> Result<Vec<Vec<Option<String>>>, HostError> {
    rows.into_iter().map(|row| {
        row.ok_or_else(|| error("NullPointerException: menu options row.length"))
    }).collect()
}

fn parse(name: &str, args: &[HostValue]) -> Result<Request, HostError> {
    match (name, args) {
        ("menu" | "followUpMenu", [id, title, message, options]) => Ok(Request::Menu {
            id: number(id)? as i32,
            title: nullable_string(title)?,
            message: nullable_string(message)?,
            options: menu_options(options)?,
            follow_up: name == "followUpMenu",
        }),
        ("hideFollowUpMenu", [id]) => Ok(Request::Hide(number(id)? as i32)),
        ("textInput", [id, title, message, length, default, numeric])
        | ("textInput", [id, title, message, length, default, numeric, _]) => Ok(Request::Text {
            id: number(id)? as i32,
            title: nullable_string(title)?,
            message: nullable_string(message)?,
            length: number(length)? as i32,
            default: nullable_string(default)?,
            numeric: boolean(numeric)?,
            allow_empty: if args.len() == 7 { Some(boolean(&args[6])?) } else { None },
        }),
        _ => Err(error(format!("No Menus.{name} overload for {} arguments", args.len()))),
    }
}

/// The body is intentionally not a network call, including in an offline game.
pub(super) fn local_call(
    menus: &mut Menus,
    headless: bool,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let request = parse(name, args)?;
    // ServerLauncher does not create the UI/scene required by these bodies.
    // hideFollowUpMenu still has its original empty-map no-op behavior.
    if headless && !matches!(&request, Request::Hide(_)) {
        return Err(error("NullPointerException: headless Menus has no UI scene"));
    }
    match request {
        Request::Menu { id, title, message, options, follow_up } => {
            // Only the outer null is normalized by the source Menus body.
            let options = options.map(nonnull_rows).transpose()?;
            if follow_up {
                menus.follow_up_menu(id, title, message, options);
            } else {
                menus.menu(id, title, message, options);
            }
        }
        Request::Hide(id) => menus.hide_follow_up_menu(id),
        Request::Text { id, title, message, length, default, numeric, allow_empty } => {
            menus.text_input(id, title, message, length, default, numeric, allow_empty.unwrap_or(false));
        }
    }
    Ok(HostValue::Undefined)
}

/// Generated broadcast and one-connection variants, not the local Menus body.
pub(super) fn call(net: &mut Net, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    let (target, args) = match args.split_first() {
        Some((HostValue::Object(HostObject::EventField(EventFieldObject::NetConnection(connection))), args)) => {
            (Target::One(Some(connection.clone())), args)
        }
        Some((HostValue::Null, args)) => (Target::One(None), args),
        _ => (Target::All, args),
    };
    let request = parse(name, args)?;
    // All five schemas have targets=server and called=none. Inactive/client
    // invocations neither dereference the target nor serialize any arguments.
    if !net.server() {
        return Ok(HostValue::Undefined);
    }
    let connection = match target {
        Target::All => None,
        Target::One(Some(connection)) => {
            let id = connection.borrow().id;
            Some(id)
        },
        Target::One(None) => return Err(error("NullPointerException: playerConnection.send")),
    };
    let packet = match request {
        Request::Menu { id, title, message, options, follow_up } => {
            let rows = options.ok_or_else(|| error("NullPointerException: menu options.length"))?;
            let rows = nonnull_rows(rows)?;
            RpcPacket::new(if follow_up { RpcId::FollowUpMenu } else { RpcId::Menu }, |out| {
                out.write_i32(id)?;
                type_io::write_string(out, title.as_deref())?;
                type_io::write_string(out, message.as_deref())?;
                type_io::write_string_array(out, &rows)
            })
        }
        Request::Hide(id) => RpcPacket::new(RpcId::HideFollowUpMenu, |out| out.write_i32(id)),
        Request::Text { id, title, message, length, default, numeric, allow_empty } => {
            RpcPacket::new(if allow_empty.is_some() { RpcId::TextInput2 } else { RpcId::TextInput }, |out| {
                out.write_i32(id)?;
                type_io::write_string(out, title.as_deref())?;
                type_io::write_string(out, message.as_deref())?;
                out.write_i32(length)?;
                type_io::write_string(out, default.as_deref())?;
                out.write_bool(numeric)?;
                if let Some(allow_empty) = allow_empty { out.write_bool(allow_empty)?; }
                Ok(())
            })
        }
    }.map_err(|failure| error(failure.to_string()))?;
    match connection {
        Some(connection) => net.send_rpc_to(connection, &packet),
        None => net.send_rpc(&packet),
    }.map_err(|failure| error(failure.to_string()))?;
    Ok(HostValue::Undefined)
}
