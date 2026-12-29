// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: desktop/src/mindustry/desktop/steam/SVars.java
// Source: desktop/src/mindustry/desktop/steam/SUser.java
// Source: desktop/src/mindustry/desktop/steam/SStats.java
// Source: core/src/mindustry/service/GameService.java
//! The Steam edition loads the official Steamworks runtime next to the executable.
//! The application thread owns the SDK, pumps its callbacks and runs service timers.
use super::{Application, native_log};
use libloading::Library;
use mindustry::{
    arc::settings::SettingValue,
    core::simulation_events::ActiveGameService,
    service::{AchievementContext, GameService, event_registration},
};
use std::{
    cell::Cell,
    error::Error,
    ffi::{CStr, CString, c_char, c_void},
    rc::Rc,
};

const APP_ID: u32 = 1_127_400;
const USER_STATS_STORED: i32 = 1102;
const STAT_SAVE_PERIOD: f32 = 2.0 * 60.0;

#[repr(C)]
struct CallbackMsg {
    user: i32,
    id: i32,
    data: *const u8,
    size: i32,
}

type Interface = *mut c_void;
type AchievementFn = unsafe extern "C" fn(Interface, *const c_char) -> bool;

struct SteamApi {
    // Function pointers and Steam interfaces are valid until SteamAPI_Shutdown.
    _library: Library,
    shutdown: unsafe extern "C" fn(),
    running: unsafe extern "C" fn() -> bool,
    run_frame: unsafe extern "C" fn(i32),
    next_callback: unsafe extern "C" fn(i32, *mut CallbackMsg) -> bool,
    free_callback: unsafe extern "C" fn(i32),
    pipe: i32,
    stats: Interface,
    get_stat: unsafe extern "C" fn(Interface, *const c_char, *mut i32) -> bool,
    set_stat: unsafe extern "C" fn(Interface, *const c_char, i32) -> bool,
    get_achievement: unsafe extern "C" fn(Interface, *const c_char, *mut bool) -> bool,
    set_achievement: AchievementFn,
    clear_achievement: AchievementFn,
    store_stats: unsafe extern "C" fn(Interface) -> bool,
    updated: Cell<bool>,
    user: Interface,
    get_id: unsafe extern "C" fn(Interface) -> u64,
    friends: Interface,
    persona_name: unsafe extern "C" fn(Interface) -> *const c_char,
    rich_presence: unsafe extern "C" fn(Interface, *const c_char, *const c_char) -> bool,
}

impl SteamApi {
    fn start() -> Result<Option<Self>, Box<dyn Error>> {
        let filename = if cfg!(all(windows, target_pointer_width = "64")) {
            "steam_api64.dll"
        } else if cfg!(windows) {
            "steam_api.dll"
        } else if cfg!(target_os = "macos") {
            "libsteam_api.dylib"
        } else {
            "libsteam_api.so"
        };
        let path = std::env::current_exe()?.with_file_name(filename);
        // SAFETY: these are the flat C exports of the SDK used by steamworks4j
        // (UserStats013, Friends018, User023). Resolve all before starting the SDK.
        unsafe {
            let library = Library::new(path)?;
            let init =
                *library.get::<unsafe extern "C" fn(*mut c_char) -> i32>(b"SteamAPI_InitFlat")?;
            let restart = *library
                .get::<unsafe extern "C" fn(u32) -> bool>(b"SteamAPI_RestartAppIfNecessary")?;
            let dispatch =
                *library.get::<unsafe extern "C" fn()>(b"SteamAPI_ManualDispatch_Init")?;
            let pipe = *library.get::<unsafe extern "C" fn() -> i32>(b"SteamAPI_GetHSteamPipe")?;
            let stats = *library
                .get::<unsafe extern "C" fn() -> Interface>(b"SteamAPI_SteamUserStats_v013")?;
            let user =
                *library.get::<unsafe extern "C" fn() -> Interface>(b"SteamAPI_SteamUser_v023")?;
            let friends = *library
                .get::<unsafe extern "C" fn() -> Interface>(b"SteamAPI_SteamFriends_v018")?;
            let shutdown = *library.get::<unsafe extern "C" fn()>(b"SteamAPI_Shutdown")?;
            let running = *library.get(b"SteamAPI_IsSteamRunning")?;
            let run_frame = *library.get(b"SteamAPI_ManualDispatch_RunFrame")?;
            let next_callback = *library.get(b"SteamAPI_ManualDispatch_GetNextCallback")?;
            let free_callback = *library.get(b"SteamAPI_ManualDispatch_FreeLastCallback")?;
            let get_stat = *library.get(b"SteamAPI_ISteamUserStats_GetStatInt32")?;
            let set_stat = *library.get(b"SteamAPI_ISteamUserStats_SetStatInt32")?;
            let get_achievement = *library.get(b"SteamAPI_ISteamUserStats_GetAchievement")?;
            let set_achievement = *library.get(b"SteamAPI_ISteamUserStats_SetAchievement")?;
            let clear_achievement = *library.get(b"SteamAPI_ISteamUserStats_ClearAchievement")?;
            let store_stats = *library.get(b"SteamAPI_ISteamUserStats_StoreStats")?;
            let get_id = *library.get(b"SteamAPI_ISteamUser_GetSteamID")?;
            let persona_name = *library.get(b"SteamAPI_ISteamFriends_GetPersonaName")?;
            let rich_presence = *library.get(b"SteamAPI_ISteamFriends_SetRichPresence")?;
            let mut error = [0 as c_char; 1024];
            let initialized = init(error.as_mut_ptr()) == 0;
            if restart(APP_ID) {
                if initialized {
                    shutdown();
                }
                std::process::exit(0);
            }
            if !initialized {
                native_log::error!(
                    "Steam client not running: {}",
                    CStr::from_ptr(error.as_ptr()).to_string_lossy()
                );
                return Ok(None);
            }
            dispatch();
            Ok(Some(Self {
                _library: library,
                shutdown,
                running,
                run_frame,
                next_callback,
                free_callback,
                pipe: pipe(),
                stats: stats(),
                get_stat,
                set_stat,
                get_achievement,
                set_achievement,
                clear_achievement,
                store_stats,
                updated: Cell::new(false),
                user: user(),
                get_id,
                friends: friends(),
                persona_name,
                rich_presence,
            }))
        }
    }

    fn callbacks(&self) {
        // SAFETY: the current pipe owns the callback payload until FreeLastCallback.
        // UserStatsStored_t begins with a 64-bit game ID followed by EResult.
        unsafe {
            if !(self.running)() {
                return;
            }
            (self.run_frame)(self.pipe);
            let mut message = CallbackMsg {
                user: 0,
                id: 0,
                data: std::ptr::null(),
                size: 0,
            };
            while (self.next_callback)(self.pipe, &mut message) {
                if message.id == USER_STATS_STORED {
                    let result = message.data.add(8).cast::<i32>().read_unaligned();
                    native_log::info!("Stored stats: {result}");
                    if result == 1 {
                        self.updated.set(false);
                    }
                }
                (self.free_callback)(self.pipe);
            }
        }
    }
}

impl Drop for SteamApi {
    fn drop(&mut self) {
        // This object exists only after successful initialization. The library
        // remains loaded for the duration of shutdown.
        unsafe { (self.shutdown)() };
    }
}

#[derive(Clone)]
struct SStats(Rc<SteamApi>);
impl GameService for SStats {
    fn enabled(&self) -> bool {
        true
    }
    fn complete_achievement(&mut self, name: &str) {
        let name = CString::new(name).unwrap();
        unsafe {
            (self.0.set_achievement)(self.0.stats, name.as_ptr());
            (self.0.store_stats)(self.0.stats);
        }
    }
    fn clear_achievement(&mut self, name: &str) {
        let name = CString::new(name).unwrap();
        unsafe {
            (self.0.clear_achievement)(self.0.stats, name.as_ptr());
            (self.0.store_stats)(self.0.stats);
        }
    }
    fn is_achieved(&self, name: &str) -> bool {
        let mut achieved = false;
        let name = CString::new(name).unwrap();
        unsafe { (self.0.get_achievement)(self.0.stats, name.as_ptr(), &mut achieved) && achieved }
    }
    fn get_stat(&self, name: &str, default: i32) -> i32 {
        let mut value = 0;
        let name = CString::new(name).unwrap();
        if unsafe { (self.0.get_stat)(self.0.stats, name.as_ptr(), &mut value) } {
            value
        } else {
            default
        }
    }
    fn set_stat(&mut self, name: &str, amount: i32) {
        let name = CString::new(name).unwrap();
        unsafe { (self.0.set_stat)(self.0.stats, name.as_ptr(), amount) };
    }
    fn store_stats(&mut self) {
        self.0.updated.set(true);
    }
}

pub(super) struct Steam {
    api: Option<Rc<SteamApi>>,
    error: Option<String>,
}

impl Steam {
    pub(super) fn new(steam_edition: bool) -> Self {
        let mut client = Self {
            api: None,
            error: None,
        };
        if steam_edition {
            match SteamApi::start() {
                Ok(api) => client.api = api.map(Rc::new),
                Err(error) => {
                    native_log::error!("Failed to load Steam native libraries: {error}");
                    client.error = Some(error.to_string());
                }
            }
        }
        client
    }

    pub(super) fn active(&self) -> bool {
        self.api.is_some()
    }

    pub(super) fn uuid(&self) -> Option<String> {
        self.api.as_ref().map(|api| {
            let steam_id = unsafe { (api.get_id)(api.user) };
            mindustry::service::random_uuid::steam_uuid(steam_id as i32)
        })
    }

    pub(super) fn update(&self) {
        if let Some(api) = &self.api {
            api.callbacks();
        }
    }
}

impl Application {
    pub(super) fn update_steam_presence(&mut self, status: &str) {
        if let Some(api) = &self.steam.api {
            let status = CString::new(status).unwrap();
            unsafe {
                (api.rich_presence)(
                    api.friends,
                    c"steam_display".as_ptr(),
                    c"#steam_status_raw".as_ptr(),
                );
                (api.rich_presence)(api.friends, c"steam_status".as_ptr(), status.as_ptr());
            }
        }
    }

    pub(super) fn activate_steam_service(&mut self) {
        if let Some(error) = self.steam.error.take() {
            self.post_native(move |app| {
                app.post_native(move |app| {
                    app.post_native(move |app| {
                        app.ui
                            .show_error_message(app.ui.bundle.format("steam.error", &[&error]));
                        Ok(())
                    });
                    Ok(())
                });
                Ok(())
            });
        }
        let Some(api) = &self.steam.api else { return };
        let name = unsafe { CStr::from_ptr((api.persona_name)(api.friends)) }
            .to_string_lossy()
            .into_owned();
        self.ui
            .settings
            .settings
            .defaults("name", SettingValue::String(name.clone()));
        let player = self.logic.players.player_mut(self.local_player_id);
        if player.name.as_deref() == Some("") {
            player.name = Some(name.clone());
            self.ui
                .settings
                .settings
                .put("name", SettingValue::String(name));
        }
        self.service = Some(ActiveGameService::new(
            Box::new(SStats(Rc::clone(api))),
            &self.ui.settings.settings,
        ));
        event_registration::init(&self.simulation_events, true);
        let timer = self.logic.world.app_tasks.timer();
        let interval = ActiveGameService::UPDATE_INTERVAL_SECONDS;
        timer.schedule_repeating(
            self.native_app_tasks.repeating(|app| {
                let player = app.logic.players.player(app.local_player_id);
                app.service.as_mut().unwrap().check_update(
                    &app.logic.state,
                    &app.logic.world,
                    &app.logic.units,
                    player.team,
                    &AchievementContext {
                        console_shown: app.ui.menu.console_shown,
                        username: &app.os_username,
                    },
                );
                Ok(())
            }),
            interval,
            interval,
            -1,
        );
        timer.schedule_repeating(
            self.native_app_tasks.repeating(|app| {
                let api = app.steam.api.as_ref().unwrap();
                if api.updated.get() {
                    unsafe { (api.store_stats)(api.stats) };
                }
                Ok(())
            }),
            STAT_SAVE_PERIOD,
            STAT_SAVE_PERIOD,
            -1,
        );
    }
}
