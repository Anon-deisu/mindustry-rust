// Source: core/src/mindustry/net/BeControl.java
// Source: core/src/mindustry/ui/fragments/MenuFragment.java
use crate::{Application, mod_catalog::get_text};
use mindustry::{
    net::be_control::{BeControl, Build, Event, UPDATE_INTERVAL},
    ui::menus::MenuCommand,
};
use std::io;

impl Application {
    pub(super) fn init_be_control(&mut self) {
        if self.ui.menu.platform.mobile
            || !BeControl::active(&self.version, self.ui.menu.platform.steam)
        {
            return;
        }
        self.ui.menu.be_check = true;
        self.be_control = Some(BeControl::new(&self.version, false));
        // This queue first runs when ClientLauncher has completed loading.
        self.logic.world.app_tasks.timer().schedule_repeating(
            self.native_app_tasks
                .repeating(|app| app.check_be_update(false)),
            UPDATE_INTERVAL,
            UPDATE_INTERVAL,
            -1,
        );
    }

    pub(super) fn check_be_update(&mut self, manual: bool) -> io::Result<()> {
        self.be_control
            .as_ref()
            .unwrap()
            .check_update(manual, get_text)?;
        if manual {
            self.ui.loading.show("@loading");
        }
        Ok(())
    }

    pub(super) fn download_be_build(&mut self, build: Build) -> io::Result<()> {
        let directory = self.ui.settings.settings.get_data_directory();
        let transfer = self
            .be_control
            .as_ref()
            .unwrap()
            .download(build, &directory, |url| {
                let body = ureq::get(url)
                    .header("User-Agent", "Mindustry")
                    .call()?
                    .into_body();
                Ok((body.content_length().unwrap_or(0), body.into_reader()))
            })?;
        self.ui.menus.show_be_download(transfer);
        Ok(())
    }

    pub(super) fn poll_be_control(&mut self) {
        let Some(control) = &mut self.be_control else {
            return;
        };
        self.ui.menu.be_time = self.logic.time.time;
        while let Some(event) = control.poll() {
            match event {
                Event::Checked { manual, update } => {
                    if let Some(build) = update {
                        self.ui.menu.be_update_available = true;
                        let title = format!(
                            "{} {}",
                            self.ui.bundle.format("be.update", &[""]),
                            build.number
                        );
                        // MindustryBuilds publishes Java archives, not binaries for this launcher.
                        let message = if self.ui.bundle.locale().starts_with("zh") {
                            "下载上游 Java 版 JAR 文件？Rust 版不会被替换或重启。"
                        } else {
                            "Download the upstream Java build (.jar)? This does not replace or restart the Rust client."
                        };
                        self.ui.menus.custom_confirm(
                            title,
                            message.to_owned(),
                            "@ok",
                            "@be.ignore",
                            MenuCommand::DownloadBeBuild(build),
                        );
                    } else if manual {
                        self.ui.show_info("@be.noupdates");
                    }
                    if manual {
                        self.ui.loading.hide();
                    }
                }
                Event::Size(_) => {}
                Event::Saved(result) => {
                    self.ui.menus.hide_be_download();
                    match result {
                        Ok(path) => self
                            .ui
                            .show_info(format!("Java (.jar)\n{}", path.display())),
                        Err(error) => self.ui.show_exception("", &io::Error::other(error)),
                    }
                }
            }
        }
    }
}
