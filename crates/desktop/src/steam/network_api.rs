// Source: desktop/src/mindustry/desktop/steam/SNet.java
// Steamworks ABI: steamworks4j native/include/{steam_api_flat,steamnetworkingtypes,
// isteamnetworkingsockets,isteammatchmaking,isteamfriends,isteamutils}.h
use crate::steam_stats::{Steam, SteamLifetime};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    io, ptr,
    sync::Arc,
};

type Interface = *mut c_void;
type GetInterface = unsafe extern "C" fn() -> Interface;
type Identity = [u8; 136]; // SteamNetworkingIdentity is packed to one byte.
type LobbyInt = unsafe extern "C" fn(Interface, u64) -> i32;
type LobbySetInt = unsafe extern "C" fn(Interface, u64, i32) -> bool;
type LobbyFilter = unsafe extern "C" fn(Interface, i32);

pub(super) const OK: i32 = 1;
pub(super) const NO_CONNECTION: i32 = 3;
pub(super) const INVALID_PARAM: i32 = 8;
pub(super) const INVALID_STATE: i32 = 11;
pub(super) const LIMIT_EXCEEDED: i32 = 25;
pub(super) const IGNORED: i32 = 41;
pub(super) const MESSAGE_LIMIT: usize = 16_384;

pub(super) const CONNECTING: i32 = 1;
pub(super) const CONNECTED: i32 = 3;
pub(super) const CLOSED_BY_PEER: i32 = 4;
pub(super) const PROBLEM_DETECTED_LOCALLY: i32 = 5;

pub(super) const GAME_LOBBY_JOIN_REQUESTED: i32 = 333;
pub(super) const LOBBY_INVITE: i32 = 503;
pub(super) const LOBBY_ENTER: i32 = 504;
pub(super) const LOBBY_CHAT_UPDATE: i32 = 506;
pub(super) const LOBBY_MATCH_LIST: i32 = 510;
pub(super) const LOBBY_CREATED: i32 = 513;
pub(super) const CALL_COMPLETED: i32 = 703;
pub(super) const CONNECTION_STATUS_CHANGED: i32 = 1221;

#[repr(C)]
pub(super) struct ApiCallCompleted {
    pub call: u64,
    pub callback: i32,
    size: u32,
}

#[repr(C)]
#[cfg_attr(not(windows), repr(packed(4)))]
pub(super) struct LobbyCreated {
    pub result: i32,
    pub lobby: u64,
}

#[repr(C)]
#[cfg_attr(not(windows), repr(packed(4)))]
pub(super) struct LobbyEnter {
    pub lobby: u64,
    permissions: u32,
    locked: u8,
    pub response: u32,
}

#[repr(C)]
#[cfg_attr(not(windows), repr(packed(4)))]
pub(super) struct LobbyChatUpdate {
    pub lobby: u64,
    pub member: u64,
    pub changer: u64,
    pub changes: u32,
}

#[repr(C)]
#[cfg_attr(not(windows), repr(packed(4)))]
struct ConnectionInfo {
    remote: Identity,
    user_data: i64,
    listen: u32,
    address: [u8; 18],
    padding: u16,
    remote_pop: u32,
    relay_pop: u32,
    state: i32,
    reason: i32,
    debug: [u8; 128],
    description: [u8; 128],
    flags: i32,
    reserved: [u32; 63],
}
#[repr(C)]
#[cfg_attr(not(windows), repr(packed(4)))]
struct StatusChanged {
    connection: u32,
    info: ConnectionInfo,
    old_state: i32,
}

/// Only the prefix is read. The SDK retains ownership until Release().
#[repr(C)]
struct Message {
    data: *const u8,
    size: i32,
}

/// Sockets are callable on the Steam read thread. Use the SDK's interface
/// accessor there instead of passing a raw interface pointer across threads.
pub(super) struct SocketIo {
    _steam: Arc<SteamLifetime>,
    sockets: GetInterface,
    send: unsafe extern "C" fn(Interface, u32, *const u8, u32, i32, *mut i64) -> i32,
    receive: unsafe extern "C" fn(Interface, u32, *mut *mut Message, i32) -> i32,
    release: unsafe extern "C" fn(*mut Message),
}
impl SocketIo {
    pub fn send(&self, connection: u32, bytes: &[u8], flags: i32) -> i32 {
        // Steam copies the message before returning, including for reliable sends.
        unsafe {
            (self.send)(
                (self.sockets)(), connection, bytes.as_ptr(), bytes.len() as u32, flags,
                ptr::null_mut(),
            )
        }
    }

    pub fn receive(&self, connection: u32, buffer: &mut [u8; MESSAGE_LIMIT]) -> io::Result<usize> {
        let mut message = ptr::null_mut();
        // A successful receive grants one reference. Copy the packet and release
        // it before deserializing, just like SteamNetworkingSocketsNative.
        unsafe {
            if (self.receive)((self.sockets)(), connection, &mut message, 1) <= 0 {
                return Ok(0);
            }
            let size = (*message).size as usize;
            if size > MESSAGE_LIMIT {
                (self.release)(message);
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Steam message exceeds {MESSAGE_LIMIT} bytes: {size}"),
                ));
            }
            if size != 0 {
                ptr::copy_nonoverlapping((*message).data, buffer.as_mut_ptr(), size);
            }
            (self.release)(message);
            Ok(size)
        }
    }
}

pub(super) struct NetworkApi {
    pub io: Arc<SocketIo>,
    sockets: Interface,
    utils: Interface,
    matchmaking: Interface,
    friends: Interface,
    listen: unsafe extern "C" fn(Interface, i32, i32, *const c_void) -> u32,
    connect: unsafe extern "C" fn(Interface, *const Identity, i32, i32, *const c_void) -> u32,
    accept: unsafe extern "C" fn(Interface, u32) -> i32,
    close: unsafe extern "C" fn(Interface, u32, i32, *const c_char, bool) -> bool,
    close_listener: unsafe extern "C" fn(Interface, u32) -> bool,
    configure: unsafe extern "C" fn(Interface, u32, i32, i32) -> bool,
    set_id: unsafe extern "C" fn(*mut Identity, u64),
    get_id: unsafe extern "C" fn(*const Identity) -> u64,
    list: unsafe extern "C" fn(Interface) -> u64,
    count_filter: LobbyFilter,
    distance_filter: LobbyFilter,
    lobby: unsafe extern "C" fn(Interface, i32) -> u64,
    create: unsafe extern "C" fn(Interface, i32, i32) -> u64,
    join: unsafe extern "C" fn(Interface, u64) -> u64,
    leave: unsafe extern "C" fn(Interface, u64),
    members: LobbyInt,
    limit: LobbyInt,
    set_limit: LobbySetInt,
    set_type: LobbySetInt,
    owner: unsafe extern "C" fn(Interface, u64) -> u64,
    data: unsafe extern "C" fn(Interface, u64, *const c_char) -> *const c_char,
    set_data: unsafe extern "C" fn(Interface, u64, *const c_char, *const c_char) -> bool,
    invite: unsafe extern "C" fn(Interface, u64),
    persona: unsafe extern "C" fn(Interface, u64) -> *const c_char,
}
impl NetworkApi {
    pub fn load(steam: &Steam) -> Result<Self, libloading::Error> {
        let lib = steam.library().unwrap();
        // The active Steam client owns the flat API library. SocketIo's Arc
        // keeps all exports valid through thread join and connection shutdown.
        unsafe {
            let sockets = *lib.get::<GetInterface>(b"SteamAPI_SteamNetworkingSockets_SteamAPI_v012")?;
            Ok(Self {
                io: Arc::new(SocketIo {
                    _steam: steam.lifetime().unwrap(),
                    sockets,
                    send: *lib.get(b"SteamAPI_ISteamNetworkingSockets_SendMessageToConnection")?,
                    receive: *lib.get(b"SteamAPI_ISteamNetworkingSockets_ReceiveMessagesOnConnection")?,
                    release: *lib.get(b"SteamAPI_SteamNetworkingMessage_t_Release")?,
                }),
                sockets: sockets(),
                utils: lib.get::<GetInterface>(b"SteamAPI_SteamNetworkingUtils_SteamAPI_v004")?(),
                matchmaking: lib.get::<GetInterface>(b"SteamAPI_SteamMatchmaking_v009")?(),
                friends: lib.get::<GetInterface>(b"SteamAPI_SteamFriends_v018")?(),
                listen: *lib.get(b"SteamAPI_ISteamNetworkingSockets_CreateListenSocketP2P")?,
                connect: *lib.get(b"SteamAPI_ISteamNetworkingSockets_ConnectP2P")?,
                accept: *lib.get(b"SteamAPI_ISteamNetworkingSockets_AcceptConnection")?,
                close: *lib.get(b"SteamAPI_ISteamNetworkingSockets_CloseConnection")?,
                close_listener: *lib.get(b"SteamAPI_ISteamNetworkingSockets_CloseListenSocket")?,
                configure: *lib.get(b"SteamAPI_ISteamNetworkingUtils_SetConnectionConfigValueInt32")?,
                set_id: *lib.get(b"SteamAPI_SteamNetworkingIdentity_SetSteamID64")?,
                get_id: *lib.get(b"SteamAPI_SteamNetworkingIdentity_GetSteamID64")?,
                list: *lib.get(b"SteamAPI_ISteamMatchmaking_RequestLobbyList")?,
                count_filter: *lib.get(b"SteamAPI_ISteamMatchmaking_AddRequestLobbyListResultCountFilter")?,
                distance_filter: *lib.get(b"SteamAPI_ISteamMatchmaking_AddRequestLobbyListDistanceFilter")?,
                lobby: *lib.get(b"SteamAPI_ISteamMatchmaking_GetLobbyByIndex")?,
                create: *lib.get(b"SteamAPI_ISteamMatchmaking_CreateLobby")?,
                join: *lib.get(b"SteamAPI_ISteamMatchmaking_JoinLobby")?,
                leave: *lib.get(b"SteamAPI_ISteamMatchmaking_LeaveLobby")?,
                members: *lib.get(b"SteamAPI_ISteamMatchmaking_GetNumLobbyMembers")?,
                limit: *lib.get(b"SteamAPI_ISteamMatchmaking_GetLobbyMemberLimit")?,
                set_limit: *lib.get(b"SteamAPI_ISteamMatchmaking_SetLobbyMemberLimit")?,
                set_type: *lib.get(b"SteamAPI_ISteamMatchmaking_SetLobbyType")?,
                owner: *lib.get(b"SteamAPI_ISteamMatchmaking_GetLobbyOwner")?,
                data: *lib.get(b"SteamAPI_ISteamMatchmaking_GetLobbyData")?,
                set_data: *lib.get(b"SteamAPI_ISteamMatchmaking_SetLobbyData")?,
                invite: *lib.get(b"SteamAPI_ISteamFriends_ActivateGameOverlayInviteDialog")?,
                persona: *lib.get(b"SteamAPI_ISteamFriends_GetFriendPersonaName")?,
            })
        }
    }

    pub fn status(&self, data: &[u8]) -> (u32, u64, i32, i32) {
        // SteamNetConnectionStatusChangedCallback_t owns its embedded identity.
        let event = unsafe { data.as_ptr().cast::<StatusChanged>().read_unaligned() };
        let remote = unsafe { (self.get_id)(&event.info.remote) };
        (event.connection, remote, event.info.state, event.old_state)
    }
    pub fn listen(&self) -> u32 {
        unsafe { (self.listen)(self.sockets, 0, 0, ptr::null()) }
    }
    pub fn connect(&self, user: u64) -> u32 {
        let mut identity = [0; 136];
        unsafe {
            (self.set_id)(&mut identity, user);
            (self.connect)(self.sockets, &identity, 0, 0, ptr::null())
        }
    }
    pub fn accept(&self, connection: u32) -> i32 {
        unsafe {
            for key in [11, 10] { // SendRateMax, SendRateMin
                (self.configure)(self.utils, connection, key, 1024 * 1024);
            }
            (self.accept)(self.sockets, connection)
        }
    }
    pub fn close(&self, connection: u32) {
        unsafe { (self.close)(self.sockets, connection, 0, ptr::null(), false) };
    }
    pub fn close_listener(&self, socket: u32) {
        unsafe { (self.close_listener)(self.sockets, socket) };
    }
    pub fn request_lobbies(&self) -> u64 {
        unsafe {
            (self.count_filter)(self.matchmaking, 32);
            (self.distance_filter)(self.matchmaking, 3);
            (self.list)(self.matchmaking)
        }
    }
    pub fn lobby(&self, index: i32) -> u64 {
        unsafe { (self.lobby)(self.matchmaking, index) }
    }
    pub fn create(&self, public: bool, limit: i32) -> u64 {
        unsafe { (self.create)(self.matchmaking, if public { 2 } else { 1 }, limit) }
    }
    pub fn join(&self, lobby: u64) -> u64 {
        unsafe { (self.join)(self.matchmaking, lobby) }
    }
    pub fn leave(&self, lobby: u64) {
        unsafe { (self.leave)(self.matchmaking, lobby) }
    }
    pub fn members(&self, lobby: u64) -> i32 {
        unsafe { (self.members)(self.matchmaking, lobby) }
    }
    pub fn limit(&self, lobby: u64) -> i32 {
        unsafe { (self.limit)(self.matchmaking, lobby) }
    }
    pub fn update_lobby(&self, lobby: u64, public: bool, limit: i32) {
        unsafe {
            (self.set_type)(self.matchmaking, lobby, if public { 2 } else { 1 });
            (self.set_limit)(self.matchmaking, lobby, limit);
        }
    }
    pub fn owner(&self, lobby: u64) -> u64 {
        unsafe { (self.owner)(self.matchmaking, lobby) }
    }
    pub fn data(&self, lobby: u64, key: &CStr) -> String {
        unsafe { CStr::from_ptr((self.data)(self.matchmaking, lobby, key.as_ptr())) }
            .to_string_lossy().into_owned()
    }
    pub fn set_data(&self, lobby: u64, key: &CStr, value: &str) {
        let value = CString::new(value).unwrap();
        unsafe { (self.set_data)(self.matchmaking, lobby, key.as_ptr(), value.as_ptr()) };
    }
    pub fn invite(&self, lobby: u64) {
        unsafe { (self.invite)(self.friends, lobby) }
    }
    pub fn persona(&self, user: u64) -> String {
        unsafe { CStr::from_ptr((self.persona)(self.friends, user)) }.to_string_lossy().into_owned()
    }
}

/// CSteamID::IsValid in steamclientpublic.h (server IDs only; lobby IDs
/// are passed directly to JoinLobby by SNet.connectClient).
pub(super) fn valid_id(id: u64) -> bool {
    let universe = id >> 56;
    let kind = (id >> 52) & 15;
    let instance = (id >> 32) & 0x000f_ffff;
    let account = id as u32;
    (1..=4).contains(&universe) && match kind {
        1 => account != 0 && instance == 1,
        3 => account != 0,
        7 => account != 0 && instance == 0,
        2 | 4..=6 | 8..=10 => true,
        _ => false,
    }
}
