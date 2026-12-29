// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: desktop/src/mindustry/desktop/steam/SVars.java
// Source: desktop/src/mindustry/desktop/steam/SUser.java
// Source: desktop/src/mindustry/desktop/steam/SStats.java
// Source: core/src/mindustry/service/GameService.java
//! The Steam edition loads the official Steamworks runtime next to the executable.
//! The application thread owns the SDK, pumps its callbacks and runs service timers.
use super::{Application, native_log, steam::SNet, steam_workshop::SWorkshop};
use libloading::Library;
use mindustry::{
    arc::{events::EventListener, settings::SettingValue},
    content::{Blocks, Items, Planets, SectorPresets, runtime_context::unlockable_content_value},
    core::simulation_events::{ActiveGameService, SimulationEventBus, SimulationEvents},
    ctype::ContentType,
    game::event_type::{ResearchEvent, SectorLaunchLoadoutEvent, Trigger, UnlockEvent},
    service::{
        Achievement, AchievementContext, GameService, building_achievements, event_registration,
    },
};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    ffi::{CStr, CString, c_char, c_void},
    rc::Rc,
    sync::Arc,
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
type SteamCallback = Box<dyn Fn(&Steam, i32, &[u8])>;

/// Native network workers hold this lease until they have stopped using the SDK.
pub(super) struct SteamLifetime {
    library: Library,
    shutdown: unsafe extern "C" fn(),
}
struct SteamApi {
    lifetime: Arc<SteamLifetime>,
    running: unsafe extern "C" fn() -> bool,
    run_frame: unsafe extern "C" fn(i32),
    next_callback: unsafe extern "C" fn(i32, *mut CallbackMsg) -> bool,
    free_callback: unsafe extern "C" fn(i32),
    get_call_result: unsafe extern "C" fn(i32, u64, *mut c_void, i32, i32, *mut bool) -> bool,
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
            let get_call_result = *library.get(b"SteamAPI_ManualDispatch_GetAPICallResult")?;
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
                lifetime: Arc::new(SteamLifetime { library, shutdown }),
                running,
                run_frame,
                next_callback,
                free_callback,
                get_call_result,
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

    fn callbacks(&self, steam: &Steam) {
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
                let data = if message.size == 0 {
                    &[]
                } else {
                    std::slice::from_raw_parts(message.data, message.size as usize)
                };
                for listener in steam.callbacks.borrow().iter() {
                    listener(steam, message.id, data);
                }
                (self.free_callback)(self.pipe);
            }
        }
    }
}

impl Drop for SteamLifetime {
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

#[derive(Default)]
pub(super) struct Steam {
    api: Option<Rc<SteamApi>>,
    error: Option<String>,
    callbacks: RefCell<Vec<SteamCallback>>,
}

impl Steam {
    pub(super) fn initialize(
        steam_edition: bool,
        events: &SimulationEventBus,
    ) -> (Self, Option<Rc<SNet>>, SWorkshop) {
        if !steam_edition {
            return Default::default();
        }
        // DesktopLauncher sets Vars.steam only after all Steam interfaces load.
        // Register the network event listeners last so a failed SDK load leaves
        // the normal desktop transport and UI untouched.
        let start = || -> Result<_, Box<dyn Error>> {
            let steam = Self {
                api: SteamApi::start()?.map(Rc::new),
                ..Self::default()
            };
            let workshop = SWorkshop::new(&steam)?;
            let net = SNet::new(&steam, events)?;
            Ok((steam, net, workshop))
        };
        match start() {
            Ok(platform) => platform,
            Err(error) => {
                native_log::error!("Failed to load Steam native libraries: {error}");
                let path = format!("steam-error-log-{}.txt", mindustry::arc::util::Time::nanos());
                let message = error.to_string();
                if let Err(error) = std::fs::write(path, &message) {
                    native_log::error!("{error}");
                }
                let steam = Self {
                    error: Some(message),
                    ..Self::default()
                };
                (steam, None, SWorkshop::default())
            }
        }
    }

    pub(super) fn active(&self) -> bool {
        self.api.is_some()
    }

    pub(super) fn library(&self) -> Option<&Library> {
        self.api.as_ref().map(|api| &api.lifetime.library)
    }

    pub(super) fn lifetime(&self) -> Option<Arc<SteamLifetime>> {
        self.api.as_ref().map(|api| Arc::clone(&api.lifetime))
    }

    pub(super) fn add_callback(&self, handler: impl Fn(&Steam, i32, &[u8]) + 'static) {
        self.callbacks.borrow_mut().push(Box::new(handler));
    }

    /// # Safety
    /// Called during SteamAPICallCompleted_t dispatch. T must be the SDK ABI
    /// structure corresponding to callback_id, with the platform's SDK packing.
    pub(super) unsafe fn call_result<T>(&self, api_call: u64, callback_id: i32) -> Option<T> {
        let api = self.api.as_ref().unwrap();
        let mut result = std::mem::MaybeUninit::<T>::uninit();
        let mut failed = false;
        unsafe {
            ((api.get_call_result)(
                api.pipe,
                api_call,
                result.as_mut_ptr().cast(),
                std::mem::size_of::<T>() as i32,
                callback_id,
                &mut failed,
            ) && !failed)
                .then(|| result.assume_init())
        }
    }

    pub(super) fn user_id(&self) -> Option<u64> {
        self.api
            .as_ref()
            .map(|api| unsafe { (api.get_id)(api.user) })
    }

    pub(super) fn uuid(&self) -> Option<String> {
        self.user_id()
            .map(|id| mindustry::service::random_uuid::steam_uuid(id as i32))
    }

    pub(super) fn update(&self) {
        if let Some(api) = &self.api {
            api.callbacks(self);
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
        self.ui.editor.steam_player_name = Some(name.clone());
        self.ui
            .settings
            .settings
            .defaults("name", SettingValue::String(name.clone()));
        let player = self.logic.players.player_mut(self.local_player_id);
        if player.name.as_deref() == Some("") {
            player.name = Some(name.clone());
            self.ui.join.name.clone_from(&name);
            self.ui.host.name.clone_from(&name);
            self.ui
                .settings
                .settings
                .put("name", SettingValue::String(name));
        }
        self.service = Some(ActiveGameService::new(
            Box::new(SStats(Rc::clone(api))),
            &self.ui.settings.settings,
        ));
        self.register_steam_achievements();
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
                        console_shown: app.ui.menu.console_shown(),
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

    fn register_steam_achievements(&mut self) {
        let service = self.service.as_mut().unwrap();
        let context = AchievementContext {
            console_shown: self.ui.menu.console_shown(),
            username: &self.os_username,
        };
        let world = &self.logic.world;
        let state = &self.logic.state;
        let client = self.net.client();
        building_achievements::register(&self.simulation_events, world, service, &context);
        for (item, achievement) in [
            (Items::THORIUM, Achievement::ObtainThorium),
            (Items::TITANIUM, Achievement::ObtainTitanium),
        ] {
            if world.items[item as usize].unlocked_rules(client, &state.rules.researched) {
                service.complete(achievement, &context);
            }
        }
        for (id, achievement) in [
            (SectorPresets::ORIGIN, Achievement::CompleteErekir),
            (
                SectorPresets::PLANETARY_TERMINAL,
                Achievement::CompleteSerpulo,
            ),
        ] {
            let key = self.sector_presets.all[id as usize].sector.unwrap();
            if self.planets.all[key.planet as usize].sectors[key.id as usize]
                .is_captured(state, client)
            {
                service.complete(achievement, &context);
            }
        }
        if !self.mods.mods.is_empty() {
            service.complete(Achievement::InstallMod, &context);
        }
        let router = self
            .native
            .as_ref()
            .unwrap()
            .renderer
            .content_icons()
            .unicode_str("router");
        if self.ui.bundle.get("ok") == Some(router.repeat(2).as_str()) {
            service.complete(Achievement::RouterLanguage, &context);
        }
        if self.planets.all[Planets::SERPULO as usize]
            .sectors
            .iter()
            .all(|sector| sector.is_captured(state, client))
        {
            service.complete(Achievement::CaptureAllSectors, &context);
        }

        let check_loadout = self.native_app_tasks.repeating(|app| {
            let player = app.logic.players.player(app.local_player_id);
            if app.logic.state.is_campaign()
                && player
                    .core(&app.logic.state, &app.logic.world, &app.logic.units)
                    .is_some_and(|core| core.items.as_ref().unwrap().total() >= 10_000)
            {
                app.service.as_mut().unwrap().complete(
                    Achievement::Drop10kitems,
                    &AchievementContext {
                        console_shown: app.ui.menu.console_shown(),
                        username: &app.os_username,
                    },
                );
            }
            Ok(())
        });
        self.simulation_events
            .run(Trigger::NewGame, move |_, context| {
                context.world.app_tasks.post(check_loadout.clone());
                Ok(())
            });
        let defaults = self.loadouts.all();
        self.simulation_events.on(
            &EventListener::<SimulationEvents, SectorLaunchLoadoutEvent>::new(
                move |_, context, event| {
                    if event.sector.planet == Planets::SERPULO
                        && !defaults
                            .iter()
                            .any(|schematic| Rc::ptr_eq(schematic, &event.loadout))
                    {
                        context
                            .service
                            .as_deref_mut()
                            .unwrap()
                            .complete(Achievement::LaunchCoreSchematic, &context.achievement);
                    }
                    Ok(())
                },
            ),
        );
        let restore = self.native_app_tasks.repeating(|app| {
            app.post_native(|app| {
                app.service.as_mut().unwrap().save_loaded(
                    &app.logic.state,
                    &app.logic.units,
                    &mut app.ui.settings.settings,
                    &AchievementContext {
                        console_shown: app.ui.menu.console_shown(),
                        username: &app.os_username,
                    },
                )
            });
            Ok(())
        });
        self.campaign_events
            .save_load
            .push(Box::new(move |logic, _| {
                logic.world.app_tasks.post(restore.clone());
                Ok(())
            }));

        // As with Control's auto-unlock listener, read the live tech tree on
        // the main queue, after the source event releases its world borrows.
        let check = self.native_app_tasks.repeating(|app| {
            app.check_steam_research();
            Ok(())
        });
        let research = check.clone();
        self.simulation_events
            .on(&EventListener::<SimulationEvents, ResearchEvent>::new(
                move |_, context, _| {
                    context.world.app_tasks.post(research.clone());
                    Ok(())
                },
            ));
        self.simulation_events
            .on(&EventListener::<SimulationEvents, UnlockEvent>::new(
                move |_, context, _| {
                    context.world.app_tasks.post(check.clone());
                    Ok(())
                },
            ));
        self.check_steam_research();
    }

    fn check_steam_research(&mut self) {
        let service = self.service.as_mut().unwrap();
        let context = AchievementContext {
            console_shown: self.ui.menu.console_shown(),
            username: &self.os_username,
        };
        let world = &self.logic.world;
        let client = self.net.client();
        let researched = &self.logic.state.rules.researched;
        if world
            .block(Blocks::ROUTER)
            .unlocked_rules(client, researched)
        {
            service.complete(Achievement::ResearchRouter, &context);
        }
        if self.tech_tree.all.iter().all(|&id| {
            let content = &self.tech_tree.get(id).content;
            let key = content.key();
            if key.content_type == ContentType::Team {
                self.content
                    .team_entry_ref(key.id)
                    .unlockable
                    .unlocked_rules(client, researched)
            } else {
                unlockable_content_value(
                    world,
                    &self.logic.units,
                    &self.logic.weather.definitions,
                    &self.planets,
                    &self.sector_presets,
                    content,
                )
                .unlocked_rules(client, researched)
            }
        }) {
            service.complete(Achievement::ResearchAll, &context);
        }
        if world
            .block(Blocks::MICRO_PROCESSOR)
            .unlocked_rules(client, researched)
        {
            service.complete(Achievement::ResearchLogic, &context);
        }
    }
}
