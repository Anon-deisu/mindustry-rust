// Source: core/src/mindustry/net/SteamAdmin.java
// Source: core/src/mindustry/ui/dialogs/HostDialog.java
use crate::{Application, mod_catalog::get_text, native_log};
use mindustry::net::{
    packets::KickReason,
    steam_admin::{BAN_URLS, CHECK_INTERVAL, COMMIT_URL},
};
use std::{io, sync::mpsc, thread};

pub(super) struct Fetch {
    scheduled: bool,
    results: mpsc::Receiver<String>,
    sender: mpsc::Sender<String>,
}

impl Default for Fetch {
    fn default() -> Self {
        let (sender, results) = mpsc::channel();
        Self {
            scheduled: false,
            results,
            sender,
        }
    }
}

fn latest_url(response: &str) -> Result<String, Box<dyn std::error::Error>> {
    let commit = mindustry::io::json_reader::parse_hjson(response)?;
    let revision = commit[0]["sha"].as_str().ok_or("Missing latest commit")?;
    Ok(BAN_URLS[0].replace("master", revision))
}

fn fetch(cache_bust: bool) -> Result<String, ureq::Error> {
    let url = if cache_bust {
        match latest_url(&get_text(COMMIT_URL)?) {
            Ok(url) => url,
            Err(error) => {
                native_log::error!("Failed to fetch latest commit: {error}");
                BAN_URLS[0].to_owned()
            }
        }
    } else {
        BAN_URLS[0].to_owned()
    };
    get_text(&url).or_else(|error| {
        native_log::error!("Failed to fetch Steam bans: {error}");
        get_text(BAN_URLS[1])
    })
}

impl Application {
    pub(crate) fn fetch_steam_admin(&mut self, cache_bust: bool) -> io::Result<()> {
        if !self.steam.active() {
            return Ok(());
        }
        let pending = &mut self.network_state.steam_admin_fetch;
        let sender = pending.sender.clone();
        thread::Builder::new()
            .name("SteamAdmin".into())
            .spawn(move || match fetch(cache_bust) {
                Ok(text) => {
                    let _ = sender.send(text);
                }
                Err(error) => native_log::error!("Failed to fetch Steam bans: {error}"),
            })?;
        if !pending.scheduled {
            pending.scheduled = true;
            self.logic.world.app_tasks.timer().schedule_repeating(
                self.native_app_tasks
                    .repeating(|app| app.fetch_steam_admin(false)),
                CHECK_INTERVAL,
                CHECK_INTERVAL,
                -1,
            );
        }
        Ok(())
    }

    pub(super) fn poll_steam_admin(&mut self) {
        if !self.steam.active() {
            return;
        }
        self.net_server.admins.steam_admin.public_host =
            self.ui.settings.settings.get_bool("steampublichost2");
        for text in self.network_state.steam_admin_fetch.results.try_iter() {
            self.post_native(move |app| {
                if let Err(error) = app.apply_steam_admin(&text) {
                    native_log::error!("Failed to parse Steam ban data: {error}");
                }
                Ok(())
            });
        }
    }

    fn apply_steam_admin(&mut self, text: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.net_server.admins.steam_admin.load(text)?;
        for player in self.logic.players.player_group.handles() {
            let Some(session) = self.net.connections.for_player(&player) else {
                continue;
            };
            if self
                .net_server
                .admins
                .steam_admin
                .banned_uuid(&session.borrow().uuid)
            {
                self.net_server
                    .kick(&mut self.net, session.id(), KickReason::Banned)?;
            }
        }
        Ok(())
    }
}
