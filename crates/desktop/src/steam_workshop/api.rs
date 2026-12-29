// Source: desktop/src/mindustry/desktop/steam/SWorkshop.java
// Source: steamworks4j/src/steamworks/SteamUGC.java, SteamResult.java
// ABI: steamworks4j/native/include/{steam_api_flat,isteamugc,isteamremotestorage}.h
use super::{Steam, WorkshopData, native_log};
use libloading::Library;
use std::{
    error::Error,
    ffi::{CStr, CString, c_char, c_void},
    path::PathBuf,
};

const APP_ID: u32 = 1_127_400;
pub(super) const OK: i32 = 1;
pub(super) const FILE_NOT_FOUND: i32 = 9;
const API_CALL_COMPLETED: i32 = 703;
const SUBSCRIBE: i32 = 1313;
const UNSUBSCRIBE: i32 = 1315;
const QUERY_COMPLETED: i32 = 3401;
const CREATE_ITEM: i32 = 3403;
const SUBMIT_ITEM: i32 = 3404;
const DOWNLOAD_ITEM: i32 = 3406;
const DELETE_ITEM: i32 = 3417;
type Interface = *mut c_void;
type UpdateString = unsafe extern "C" fn(Interface, u64, *const c_char) -> bool;

// The Steam SDK uses 4-byte packing on Linux, macOS and FreeBSD, 8 on Windows.
#[repr(C)]
#[cfg_attr(unix, repr(packed(4)))]
struct StringArray {
    strings: *const *const c_char,
    count: i32,
}
#[repr(C)]
#[cfg_attr(unix, repr(packed(4)))]
struct Details {
    file: u64,
    result: i32,
    file_type: i32,
    creator_app: u32,
    consumer_app: u32,
    title: [u8; 129],
    description: [u8; 8000],
    owner: u64,
    created: u32,
    updated: u32,
    added: u32,
    visibility: i32,
    banned: u8,
    accepted: u8,
    truncated: u8,
    tags: [u8; 1025],
    handle: u64,
    preview: u64,
    filename: [u8; 260],
    size: i32,
    preview_size: i32,
    url: [u8; 256],
    up: u32,
    down: u32,
    score: f32,
    children: u32,
    total_size: u64,
}
#[repr(C)]
#[cfg_attr(unix, repr(packed(4)))]
struct QueryResult {
    handle: u64,
    result: i32,
    count: u32,
    total: u32,
    cached: u8,
    next_cursor: [u8; 256],
}
#[repr(C)]
#[cfg_attr(unix, repr(packed(4)))]
struct CreateResult {
    result: i32,
    id: u64,
    agreement: u8,
}
#[repr(C)]
#[cfg_attr(unix, repr(packed(4)))]
struct SubmitResult {
    result: i32,
    agreement: u8,
    id: u64,
}
#[repr(C)]
#[cfg_attr(unix, repr(packed(4)))]
struct FileResult {
    result: i32,
    id: u64,
}

pub(super) enum Callback {
    Query {
        handle: u64,
        result: i32,
        count: u32,
    },
    Create {
        id: u64,
        result: i32,
    },
    Submit {
        id: u64,
        result: i32,
        agreement: bool,
    },
    Install {
        id: u64,
        action: &'static str,
    },
}

impl Callback {
    pub(super) fn read(steam: &Steam, event: i32, data: &[u8]) -> Option<Self> {
        if event == DOWNLOAD_ITEM {
            // DownloadItemResult_t: AppId_t, PublishedFileId_t, EResult.
            let offset = if cfg!(windows) { 8 } else { 4 };
            return Some(Self::Install {
                id: u64::from_ne_bytes(data[offset..offset + 8].try_into().unwrap()),
                action: "downloaded",
            });
        }
        if event != API_CALL_COMPLETED {
            return None;
        }
        let call = u64::from_ne_bytes(data[..8].try_into().unwrap());
        let callback = i32::from_ne_bytes(data[8..12].try_into().unwrap());
        // SAFETY: read the SDK type associated with the callback ID while
        // SteamAPI_ManualDispatch still owns SteamAPICallCompleted_t.
        unsafe {
            Some(match callback {
                QUERY_COMPLETED => {
                    let result = steam.call_result::<QueryResult>(call, callback)?;
                    Self::Query {
                        handle: result.handle,
                        result: result.result,
                        count: result.count,
                    }
                }
                CREATE_ITEM => {
                    let result = steam.call_result::<CreateResult>(call, callback)?;
                    Self::Create {
                        id: result.id,
                        result: result.result,
                    }
                }
                SUBMIT_ITEM => {
                    let result = steam.call_result::<SubmitResult>(call, callback)?;
                    Self::Submit {
                        id: result.id,
                        result: result.result,
                        agreement: result.agreement != 0,
                    }
                }
                SUBSCRIBE | UNSUBSCRIBE | DELETE_ITEM => {
                    let result = steam.call_result::<FileResult>(call, callback)?;
                    Self::Install {
                        id: result.id,
                        action: match callback {
                            SUBSCRIBE => "subscribed",
                            UNSUBSCRIBE => "unsubscribed",
                            _ => "removed",
                        },
                    }
                }
                _ => return None,
            })
        }
    }
}

pub(super) struct Ugc {
    ugc: Interface,
    friends: Interface,
    overlay: unsafe extern "C" fn(Interface, *const c_char, i32),
    subscribed_count: unsafe extern "C" fn(Interface, bool) -> u32,
    subscribed_ids: unsafe extern "C" fn(Interface, *mut u64, u32, bool) -> u32,
    install_info:
        unsafe extern "C" fn(Interface, u64, *mut u64, *mut c_char, u32, *mut u32) -> bool,
    create_query: unsafe extern "C" fn(Interface, *mut u64, u32) -> u64,
    send_query: unsafe extern "C" fn(Interface, u64) -> u64,
    query_result: unsafe extern "C" fn(Interface, u64, u32, *mut Details) -> bool,
    release_query: unsafe extern "C" fn(Interface, u64) -> bool,
    create_item: unsafe extern "C" fn(Interface, u32, i32) -> u64,
    start_update: unsafe extern "C" fn(Interface, u32, u64) -> u64,
    title: UpdateString,
    description: UpdateString,
    tags: unsafe extern "C" fn(Interface, u64, *const StringArray, bool) -> bool,
    preview: UpdateString,
    content: UpdateString,
    visibility: unsafe extern "C" fn(Interface, u64, i32) -> bool,
    submit_update: unsafe extern "C" fn(Interface, u64, *const c_char) -> u64,
    update_progress: unsafe extern "C" fn(Interface, u64, *mut u64, *mut u64) -> i32,
}

impl Ugc {
    pub(super) fn new(library: &Library) -> Result<Self, libloading::Error> {
        // SAFETY: the application owns the interface DLL until after SWorkshop
        // is dropped. These symbols and parameter types are the v021 flat ABI.
        unsafe {
            let ugc =
                library.get::<unsafe extern "C" fn() -> Interface>(b"SteamAPI_SteamUGC_v021")?;
            let friends = library
                .get::<unsafe extern "C" fn() -> Interface>(b"SteamAPI_SteamFriends_v018")?;
            Ok(Self {
                ugc: ugc(),
                friends: friends(),
                overlay: *library.get(b"SteamAPI_ISteamFriends_ActivateGameOverlayToWebPage")?,
                subscribed_count: *library.get(b"SteamAPI_ISteamUGC_GetNumSubscribedItems")?,
                subscribed_ids: *library.get(b"SteamAPI_ISteamUGC_GetSubscribedItems")?,
                install_info: *library.get(b"SteamAPI_ISteamUGC_GetItemInstallInfo")?,
                create_query: *library.get(b"SteamAPI_ISteamUGC_CreateQueryUGCDetailsRequest")?,
                send_query: *library.get(b"SteamAPI_ISteamUGC_SendQueryUGCRequest")?,
                query_result: *library.get(b"SteamAPI_ISteamUGC_GetQueryUGCResult")?,
                release_query: *library.get(b"SteamAPI_ISteamUGC_ReleaseQueryUGCRequest")?,
                create_item: *library.get(b"SteamAPI_ISteamUGC_CreateItem")?,
                start_update: *library.get(b"SteamAPI_ISteamUGC_StartItemUpdate")?,
                title: *library.get(b"SteamAPI_ISteamUGC_SetItemTitle")?,
                description: *library.get(b"SteamAPI_ISteamUGC_SetItemDescription")?,
                tags: *library.get(b"SteamAPI_ISteamUGC_SetItemTags")?,
                preview: *library.get(b"SteamAPI_ISteamUGC_SetItemPreview")?,
                content: *library.get(b"SteamAPI_ISteamUGC_SetItemContent")?,
                visibility: *library.get(b"SteamAPI_ISteamUGC_SetItemVisibility")?,
                submit_update: *library.get(b"SteamAPI_ISteamUGC_SubmitItemUpdate")?,
                update_progress: *library.get(b"SteamAPI_ISteamUGC_GetItemUpdateProgress")?,
            })
        }
    }

    pub(super) fn subscribed(&self) -> Vec<u64> {
        let count = unsafe { (self.subscribed_count)(self.ugc, false) };
        let mut ids = vec![0; count as usize];
        let fetched = unsafe { (self.subscribed_ids)(self.ugc, ids.as_mut_ptr(), count, false) };
        ids.truncate(fetched as usize);
        ids
    }

    pub(super) fn install_folder(&self, id: u64) -> Option<PathBuf> {
        let mut path = [0 as c_char; 1024];
        let mut size = 0;
        let mut timestamp = 0;
        let installed = unsafe {
            (self.install_info)(
                self.ugc,
                id,
                &mut size,
                path.as_mut_ptr(),
                path.len() as u32,
                &mut timestamp,
            )
        };
        installed.then(|| {
            let folder = unsafe { CStr::from_ptr(path.as_ptr()) };
            PathBuf::from(folder.to_string_lossy().as_ref())
        })
    }

    pub(super) fn overlay(&self, url: &str) -> Result<(), Box<dyn Error>> {
        let url = CString::new(url)?;
        unsafe { (self.overlay)(self.friends, url.as_ptr(), 0) };
        Ok(())
    }

    pub(super) fn query(&self, mut id: u64) -> u64 {
        unsafe {
            let query = (self.create_query)(self.ugc, &mut id, 1);
            (self.send_query)(self.ugc, query);
            query
        }
    }

    pub(super) fn details(&self, query: u64) -> (u64, u64, i32) {
        // SWorkshop requests exactly one ID and reads detailsList.first().
        unsafe {
            let mut details: Details = std::mem::zeroed();
            (self.query_result)(self.ugc, query, 0, &mut details);
            (details.file, details.owner, details.result)
        }
    }

    pub(super) fn release(&self, query: u64) {
        unsafe { (self.release_query)(self.ugc, query) };
    }

    pub(super) fn create(&self) {
        // EWorkshopFileType::Community.
        unsafe { (self.create_item)(self.ugc, APP_ID, 0) };
    }

    pub(super) fn submit(
        &self,
        id: u64,
        data: &WorkshopData,
        changelog: Option<&str>,
        update_description: bool,
    ) -> Result<u64, Box<dyn Error>> {
        let handle = unsafe { (self.start_update)(self.ugc, APP_ID, id) };
        if update_description {
            let title = CString::new(data.title.as_str())?;
            unsafe { (self.title)(self.ugc, handle, title.as_ptr()) };
            if let Some(description) = &data.description {
                let description = CString::new(description.as_str())?;
                unsafe { (self.description)(self.ugc, handle, description.as_ptr()) };
            }
        }
        let tags = data
            .tags
            .iter()
            .map(|tag| CString::new(tag.as_str()))
            .collect::<Result<Vec<_>, _>>()?;
        let pointers = tags.iter().map(|tag| tag.as_ptr()).collect::<Vec<_>>();
        let array = StringArray {
            strings: pointers.as_ptr(),
            count: pointers.len() as i32,
        };
        let preview = CString::new(data.preview.to_string_lossy().as_bytes())?;
        let content = CString::new(data.folder.to_string_lossy().as_bytes())?;
        let change_note = CString::new(changelog.unwrap_or("<Created>"))?;
        // Steam copies the C strings synchronously into the update handle.
        unsafe {
            (self.tags)(self.ugc, handle, &array, false);
            let accepted = (self.preview)(self.ugc, handle, preview.as_ptr());
            native_log::info!(
                "PREVIEW {accepted} {} {}",
                data.preview.display(),
                data.preview.exists()
            );
            (self.content)(self.ugc, handle, content.as_ptr());
            if changelog.is_none() {
                // ERemoteStoragePublishedFileVisibility::Private.
                (self.visibility)(self.ugc, handle, 2);
            }
            (self.submit_update)(self.ugc, handle, change_note.as_ptr());
        }
        Ok(handle)
    }

    pub(super) fn progress(&self, handle: u64) -> usize {
        let mut processed = 0;
        let mut total = 0;
        unsafe { (self.update_progress)(self.ugc, handle, &mut processed, &mut total) as usize }
    }
}

/// Names displayed by SteamResult.byValue(...).name() in the error dialogs.
pub(super) fn result_name(code: i32) -> &'static str {
    match code {
        1 => "OK",
        2 => "Fail",
        3 => "NoConnection",
        5 => "InvalidPassword",
        6 => "LoggedInElsewhere",
        7 => "InvalidProtocolVer",
        8 => "InvalidParam",
        9 => "FileNotFound",
        10 => "Busy",
        11 => "InvalidState",
        12 => "InvalidName",
        13 => "InvalidEmail",
        14 => "DuplicateName",
        15 => "AccessDenied",
        16 => "Timeout",
        17 => "Banned",
        18 => "AccountNotFound",
        19 => "InvalidSteamID",
        20 => "ServiceUnavailable",
        21 => "NotLoggedOn",
        22 => "Pending",
        23 => "EncryptionFailure",
        24 => "InsufficientPrivilege",
        25 => "LimitExceeded",
        26 => "Revoked",
        27 => "Expired",
        28 => "AlreadyRedeemed",
        29 => "DuplicateRequest",
        30 => "AlreadyOwned",
        31 => "IPNotFound",
        32 => "PersistFailed",
        33 => "LockingFailed",
        34 => "LogonSessionReplaced",
        35 => "ConnectFailed",
        36 => "HandshakeFailed",
        37 => "IOFailure",
        38 => "RemoteDisconnect",
        39 => "ShoppingCartNotFound",
        40 => "Blocked",
        41 => "Ignored",
        42 => "NoMatch",
        43 => "AccountDisabled",
        44 => "ServiceReadOnly",
        45 => "AccountNotFeatured",
        46 => "AdministratorOK",
        47 => "ContentVersion",
        48 => "TryAnotherCM",
        49 => "PasswordRequiredToKickSession",
        50 => "AlreadyLoggedInElsewhere",
        51 => "Suspended",
        52 => "Cancelled",
        53 => "DataCorruption",
        54 => "DiskFull",
        55 => "RemoteCallFailed",
        56 => "PasswordUnset",
        57 => "ExternalAccountUnlinked",
        58 => "PSNTicketInvalid",
        59 => "ExternalAccountAlreadyLinked",
        60 => "RemoteFileConflict",
        61 => "IllegalPassword",
        62 => "SameAsPreviousValue",
        63 => "AccountLogonDenied",
        64 => "CannotUseOldPassword",
        65 => "InvalidLoginAuthCode",
        66 => "AccountLogonDeniedNoMail",
        67 => "HardwareNotCapableOfIPT",
        68 => "IPTInitError",
        69 => "ParentalControlRestricted",
        70 => "FacebookQueryError",
        71 => "ExpiredLoginAuthCode",
        72 => "IPLoginRestrictionFailed",
        73 => "AccountLockedDown",
        74 => "AccountLogonDeniedVerifiedEmailRequired",
        75 => "NoMatchingURL",
        76 => "BadResponse",
        77 => "RequirePasswordReEntry",
        78 => "ValueOutOfRange",
        79 => "UnexpectedError",
        80 => "Disabled",
        81 => "InvalidCEGSubmission",
        82 => "RestrictedDevice",
        83 => "RegionLocked",
        84 => "RateLimitExceeded",
        85 => "AccountLoginDeniedNeedTwoFactor",
        86 => "ItemDeleted",
        87 => "AccountLoginDeniedThrottle",
        88 => "TwoFactorCodeMismatch",
        89 => "TwoFactorActivationCodeMismatch",
        90 => "AccountAssociatedToMultiplePartners",
        91 => "NotModified",
        92 => "NoMobileDevice",
        93 => "TimeNotSynced",
        94 => "SmsCodeFailed",
        95 => "AccountLimitExceeded",
        96 => "AccountActivityLimitExceeded",
        97 => "PhoneActivityLimitExceeded",
        98 => "RefundToWallet",
        99 => "EmailSendFailure",
        100 => "NotSettled",
        101 => "NeedCaptcha",
        102 => "GSLTDenied",
        103 => "GSOwnerDenied",
        104 => "InvalidItemType",
        105 => "IPBanned",
        106 => "GLSTExpired",
        107 => "InsufficientFunds",
        108 => "TooManyPending",
        109 => "NoSiteLicensesFound",
        110 => "WGNetworkSendExceeded",
        111 => "AccountNotFriends",
        112 => "LimitedUserAccount",
        113 => "CantRemoveItem",
        114 => "AccountDeleted",
        115 => "ExistingUserCancelledLicense",
        116 => "CommunityCooldown",
        117 => "NoLauncherSpecified",
        118 => "MustAgreeToSSA",
        119 => "LauncherMigrated",
        120 => "SteamRealmMismatch",
        121 => "InvalidSignature",
        122 => "ParseFailure",
        123 => "NoVerifiedPhone",
        124 => "InsufficientBattery",
        125 => "ChargerRequired",
        126 => "CachedCredentialInvalid",
        127 => "PhoneNumberIsVOIP",
        128 => "NotSupported",
        129 => "FamilySizeLimitExceeded",
        130 => "OfflineAppCacheInvalid",
        _ => "UnknownErrorCode_NotImplementedByAPI",
    }
}
