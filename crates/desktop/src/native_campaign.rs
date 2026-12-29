// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java
// Source: core/src/mindustry/ui/dialogs/ResearchDialog.java
// Source: core/src/mindustry/ui/dialogs/LaunchLoadoutDialog.java
// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/core/UI.java (loadAnd)
//! Native campaign commands borrow the application's one simulation and persistence graph.
use mindustry::{
    arc::{events::EventListener, settings::SettingValue},
    content::{Blocks, Loadouts, Planets},
    core::{
        State,
        runtime_context::UnitFrameContext,
        sector_loader::{SectorLoadEnvironment, SectorLoader},
        simulation_events::SimulationEvents,
    },
    ctype::RuntimeUnlockContext,
    entities::{UnitCombatAccess, simulation_timers::SimulationTask},
    game::event_type::{
        GameOverEvent, PlayEvent, ResetEvent, SectorCaptureEvent, SectorLaunchEvent,
        SectorLaunchLoadoutEvent, SectorLoseEvent, Trigger, UnlockEvent, WaveEvent,
    },
    game::saves::SaveBackend,
    input::{Binding, BindingValue, Key, TouchPhase},
    net::{rpc::RpcPacket, rpc_schema::RpcId, world_reloader::WorldReloader},
    type_::{ItemSeq, SectorId},
    ui::{
        LaunchUiContext, UiAction,
        dialogs::{
            campaign_build_config::{self, CampaignBuildConfigCommand},
            launch_loadout_dialog::LaunchLoadoutCommand,
            planet_dialog::{PlanetCommand, PlanetMode},
            research_dialog::{self, CampaignView, ResearchCommand},
        },
        fragments::block_config_fragment::BuildingConfigCommand,
    },
    world::{
        BuildingRef, WorldParams,
        blocks::{
            campaign::{accelerator::AcceleratorTransition, accelerator_runtime, landing_pad},
            distribution::runtime::LogisticsBlock,
        },
    },
};
use std::{cell::Cell, io, rc::Rc};

enum SectorListener {
    LaunchDestination,
    Accelerator(BuildingRef),
}

enum CampaignTask {
    HidePlanet,
    LaunchFrom {
        from: SectorId,
        to: SectorId,
        core: BuildingRef,
    },
    ShowLaunch {
        from: SectorId,
        to: SectorId,
        core: BuildingRef,
    },
    BeginTravel {
        from: SectorId,
        to: SectorId,
    },
    Abandon,
    CorruptedSave,
    Accelerator(AcceleratorTransition),
}

#[derive(Default)]
pub(super) struct NativeCampaignState {
    pub(super) loader: Option<SectorLoader>,
    listener: Option<SectorListener>,
    high_score: Rc<Cell<bool>>,
    unlock_check_pending: Rc<Cell<bool>>,
}

struct RetainedSector {
    buildings: Vec<BuildingRef>,
    derelicts: Vec<BuildingRef>,
    plans: Vec<mindustry::game::teams::BlockPlanRef>,
}

impl super::Application {
    pub(super) fn initialize_native_campaign(&mut self) -> io::Result<()> {
        self.register_pvp_autohost();
        self.register_campaign_progress();
        let high_score = Rc::clone(&self.native_campaign.high_score);
        self.simulation_events
            .on(&mindustry::arc::events::EventListener::<
                mindustry::core::simulation_events::SimulationEvents,
                ResetEvent,
            >::new(move |_, _, _| {
                high_score.set(false);
                Ok(())
            }));
        let high_score = Rc::clone(&self.native_campaign.high_score);
        self.simulation_events
            .on(&mindustry::arc::events::EventListener::<
                mindustry::core::simulation_events::SimulationEvents,
                WaveEvent,
            >::new(move |_, context, _| {
                let key = context.state.map.high_score_key();
                if context.settings.get_int_or(&key, 0) < context.state.wave {
                    high_score.set(true);
                    context
                        .settings
                        .put(key, SettingValue::Int(context.state.wave));
                }
                Ok(())
            }));
        let assigner = self.net_server.assigner.clone();
        self.simulation_events
            .on(&mindustry::arc::events::EventListener::<
                mindustry::core::simulation_events::SimulationEvents,
                PlayEvent,
            >::new(move |events, context, _| {
                let local = context.local_player_id.unwrap();
                let current = context.players.player(local).reference.clone();
                let players = context.players.player_group.handles();
                let assign = assigner.borrow().clone();
                let team = assign(
                    context.world,
                    context.state,
                    context.players,
                    &current,
                    &players,
                )?;
                context.players.resolve_handle_mut(&current).set_team(
                    team,
                    context.world,
                    context.units.world,
                );
                context.players.add_handle(&current);
                context.set_state(events, State::Playing)
            }));
        self.logic
            .load_ai_bases(&self.config.assets, &self.content)?;
        mindustry::ai::RtsAI::register_build_damage(&self.simulation_events);
        // These are the same schematic objects, not a second loadout library.
        let loadouts = Loadouts {
            basic_shard: Rc::clone(&self.loadouts.basic_shard),
            basic_foundation: Rc::clone(&self.loadouts.basic_foundation),
            basic_nucleus: Rc::clone(&self.loadouts.basic_nucleus),
            basic_bastion: Rc::clone(&self.loadouts.basic_bastion),
        };
        self.native_campaign.loader = Some(SectorLoader::new(
            &self.planets.all,
            Rc::clone(&self.logic.bases),
            loadouts,
        ));
        Ok(())
    }

    fn register_campaign_progress(&self) {
        let tasks = self.native_app_tasks.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, GameOverEvent>::new(
            move |_, context, event| {
                let winner = event.winner;
                let team = context.players.player(context.local_player_id.unwrap()).team;
                context.net.generated_call(
                    RpcId::GameOver,
                    || {
                        context.state.stats.waves_lasted = context.state.wave;
                        context.state.won = team == winner;
                        context.world.timers.run(
                            60.0 * 3.0,
                            SimulationTask::Post(tasks.repeating(move |app| {
                                app.show_restart_dialog(winner)
                            })),
                        );
                        Ok(())
                    },
                    || RpcPacket::new(RpcId::GameOver, |out| out.write_u8(winner)),
                )
            },
        ));

        // The simulation listener cannot borrow the UI's tech tree while the
        // world is updating. Drain the check against the live tree at app.post.
        let pending = self.native_campaign.unlock_check_pending.clone();
        let check = self.native_app_tasks.repeating(|app| {
            if app.native_campaign.unlock_check_pending.get() {
                app.check_auto_unlocks()?;
            }
            Ok(())
        });
        self.simulation_events.on(&EventListener::<SimulationEvents, UnlockEvent>::new(
            move |_, context, _| {
                if !context.net.client() && !pending.replace(true) {
                    context.world.app_tasks.post(check.clone());
                }
                Ok(())
            },
        ));
        let tasks = self.native_app_tasks.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
            move |_, context, event| {
                if context.net.client() {
                    return Ok(());
                }
                let key = event.sector;
                let sector = &context.planets[key.planet as usize].sectors[key.id as usize];
                // The event precedes disabling attack mode and saving the sector.
                context.world.app_tasks.post(tasks.repeating(move |app| {
                    app.refresh_sector_mesh(key, true)?;
                    app.check_auto_unlocks()
                }));
                if event.initial_capture
                    && sector.preset.is_some_and(|id| context.presets[id as usize].is_last_sector)
                {
                    context.world.timers.run(
                        60.0 * 2.0,
                        SimulationTask::Post(tasks.repeating(move |app| {
                            app.ui.campaign_complete.show(
                                &app.planets.all[key.planet as usize],
                                &app.saves,
                            );
                            Ok(())
                        })),
                    );
                }
                Ok(())
            },
        ));
        let tasks = self.native_app_tasks.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorLoseEvent>::new(
            move |_, context, event| {
                if !context.net.client() {
                    let key = event.sector;
                    context.world.app_tasks.post(tasks.repeating(move |app| {
                        app.refresh_sector_mesh(key, false)
                    }));
                }
                Ok(())
            },
        ));
    }

    fn refresh_sector_mesh(&mut self, key: SectorId, captured: bool) -> io::Result<()> {
        let loader = self.native_campaign.loader.as_ref().unwrap();
        if let Some(generator) = loader.generators.get(&key.planet) {
            let sector = &self.planets.all[key.planet as usize].sectors[key.id as usize];
            let mut result = Ok(());
            let reload = |planet: mindustry::ContentId| {
                result = self.planet_renderer.reload_mesh_async(
                    &self.planets.all[planet as usize],
                    &self.logic.state,
                    &self.sector_presets.all,
                    &self.logic.world,
                    self.logic.network_client,
                );
            };
            if captured {
                generator.on_sector_captured(sector, reload);
            } else {
                generator.on_sector_lost(sector, reload);
            }
            result?;
        }
        Ok(())
    }

    pub(super) fn check_auto_unlocks(&mut self) -> io::Result<()> {
        self.native_campaign.unlock_check_pending.set(true);
        while !self.net.client() {
            let view = CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            };
            // UnlockEvent re-enters Control.checkAutoUnlocks from the first
            // node, so earlier nodes can depend on later entries in mod trees.
            let next = self.tech_tree.all.iter().find_map(|&id| {
                let node = self.tech_tree.get(id);
                (node.requirements.is_empty()
                    && !view.unlocked(&node.content)
                    && node.parent.is_none_or(|id| view.unlocked(&self.tech_tree.get(id).content))
                    && node.objectives.iter().all(|objective| objective.complete(&view)))
                    .then_some(id)
            });
            let Some(id) = next else { break };
            let mut unlock = None;
            view.content(&self.tech_tree.get(id).content).unlock(&mut RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: false,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |content| unlock = Some(UnlockEvent { content }),
            });
            self.fire_campaign_event(&mut unlock.unwrap())?;
        }
        self.native_campaign.unlock_check_pending.set(false);
        Ok(())
    }

    pub(super) fn campaign_dialog_covered(&self) -> bool {
        self.ui.planet_dialog.popup_shown()
            || self.ui.planet_dialog.loadouts.shown
            || self.ui.planet_dialog.campaign_rules.shown
            || self.ui.content_info.shown
            || self.ui.database.shown
            || self.ui.wave_info.shown
            || self.ui.settings.shown
            || self.ui.controls.shown
            || self.ui.difficulty_guide.shown
            || self.ui.campaign_complete.shown
            || self.ui.full_text.shown
            || self.ui.restart.shown
            || self.ui.loading.captures_input()
            || self.ui.error_message.shown()
            || self.ui.menus.shown()
    }

    pub(super) fn campaign_dialog_key(&mut self, key: Key) -> bool {
        if self.campaign_dialog_covered() {
            return false;
        }
        if self.ui.research_dialog.shown {
            if self.ui.research_dialog.select_tree
                || self.bindings.get(Binding::Research) != BindingValue::Key(key)
            {
                return false;
            }
            self.post_native(|app| {
                app.ui.research_dialog.shown = false;
                app.ui.planet_dialog.setup();
                Ok(())
            });
            return true;
        }
        if self.ui.planet_dialog.shown
            && (matches!(key, Key::Escape | Key::Back)
                || self.bindings.get(Binding::PlanetMap) == BindingValue::Key(key))
        {
            if self.ui.planet_dialog.back_closes() {
                self.post_native(|app| {
                    app.ui.planet_dialog.shown = false;
                    app.handle_planet_command(PlanetCommand::Closed)
                });
            }
            return true;
        }
        false
    }

    pub(super) fn campaign_touch(
        &mut self,
        id: u64,
        phase: TouchPhase,
        point: [f32; 2],
        time_ns: u64,
    ) {
        let accepts = !self.campaign_dialog_covered();
        if self.ui.research_dialog.shown {
            self.ui.research_dialog.touch(id, phase, point, time_ns, accepts);
        } else {
            let planet = &self.planets.all[self.ui.planet_dialog.state.planet as usize];
            self.ui.planet_dialog.touch(id, phase, point, time_ns, accepts, planet);
        }
    }

    pub(super) fn update_campaign_editor(&mut self, delta_ticks: f32) -> io::Result<()> {
        let dialog = &self.ui.planet_dialog;
        if !dialog.debug_sector_attack_edit
            || !dialog.shown
            || self.ui.research_dialog.shown
            || self.campaign_dialog_covered()
            || dialog.over_scroll_pane()
        {
            return Ok(());
        }
        let shift = if self.input.pressed(Key::RightBracket) {
            1.0
        } else if self.input.pressed(Key::LeftBracket) {
            -1.0
        } else {
            0.0
        };
        if shift != 0.0 {
            self.universe.set_seconds(
                self.universe.secondsf(self.logic.network_client) + shift * delta_ticks * 2.5,
                &mut self.ui.settings.settings,
            );
        }
        let planet = &self.planets.all[dialog.state.planet as usize];
        if self.input.tapped(Key::R) {
            self.planet_renderer.reload_mesh_async(
                planet,
                &self.logic.state,
                &self.sector_presets.all,
                &self.logic.world,
                self.logic.network_client,
            )?;
        }
        if self.input.ctrl() && self.input.tapped(Key::S) {
            let mut data = mindustry::type_::PlanetData::default();
            for sector in &planet.sectors {
                let preset = sector.preset.map(|id| &self.sector_presets.all[id as usize]);
                if let Some(preset) = preset.filter(|p| p.require_unlock) {
                    data.presets.insert(preset.name.clone(), sector.id);
                } else if sector.generate_enemy_base {
                    data.attack_sectors.push(sector.id);
                }
            }
            crate::native_log::info!(
                "Saving sectors for {}: {} presets, {} procedural attack sectors",
                planet.name,
                data.presets.len(),
                data.attack_sectors.len()
            );
            let save = || -> io::Result<()> {
                let dir = std::path::Path::new("planets");
                std::fs::create_dir_all(dir)?;
                let json = mindustry::io::json_io::write_value(&serde_json::to_value(data)?);
                std::fs::write(dir.join(format!("{}.json", planet.name)), json)
            };
            match save() {
                Ok(()) => self.ui.show_info_fade("@editor.saved"),
                Err(error) => crate::native_log::error!("{error}"),
            }
        }
        Ok(())
    }

    pub(super) fn campaign_high_score(&self) -> bool {
        self.native_campaign.high_score.get()
    }

    pub(super) fn handle_native_campaign_action(
        &mut self,
        action: UiAction,
    ) -> Result<Option<UiAction>, Box<dyn std::error::Error>> {
        match action {
            UiAction::Campaign => self.show_campaign()?,
            UiAction::PlanetCommand(command) => self.handle_planet_command(command)?,
            UiAction::ResearchCommand(command) => match command {
                ResearchCommand::Database => {
                    self.ui.planet_dialog.setup();
                    return self.handle_native_ui_action(UiAction::Database);
                }
                ResearchCommand::ContentInfo(content) => {
                    return self.handle_native_building_config_action(UiAction::ShowContentInfo(content));
                }
                ResearchCommand::Closed => self.ui.planet_dialog.setup(),
                ResearchCommand::Spend(node) => {
                    let mut outcome = research_dialog::spend(
                        self.ui.research_dialog.last_node.unwrap(),
                        node,
                        &mut self.tech_tree,
                        &mut self.logic,
                        &mut self.planets,
                        &self.sector_presets,
                        &mut self.ui.settings.settings,
                        &self.content,
                        &self.ui.bundle,
                    )?;
                    for event in &mut outcome.unlocks {
                        self.fire_campaign_event(event)?;
                    }
                    if !outcome.unlocks.is_empty() {
                        self.check_auto_unlocks()?;
                    }
                    self.ui.research_dialog.refresh(
                        &CampaignView {
                            logic: &self.logic,
                            planets: &self.planets,
                            presets: &self.sector_presets,
                            tree: &self.tech_tree,
                            bundle: &self.ui.bundle,
                        },
                        Some(&outcome),
                    );
                    if let Some(mut event) = outcome.research {
                        if let Some(audio) = &mut self.audio {
                            audio.borrow_mut().play_ui("uiUnlock");
                        }
                        self.fire_campaign_event(&mut event)?;
                    }
                }
            },
            UiAction::LaunchLoadoutCommand(command) => match command {
                LaunchLoadoutCommand::Closed => {}
                LaunchLoadoutCommand::InvalidAmount(amount) => self.ui.show_info(
                    self.ui
                        .bundle
                        .format("configure.invalid", &[&amount.to_string()]),
                ),
                LaunchLoadoutCommand::Launch { from, to, core: _ } => {
                    self.launch_campaign_loadout(from, to)?;
                    // The source confirm callback completes before the child is hidden.
                    self.ui.planet_dialog.loadouts.launch_completed();
                }
            },
            UiAction::BuildingConfig(BuildingConfigCommand::Campaign { building, command }) => {
                self.handle_campaign_building_command(building, command)?;
            }
            action => return Ok(Some(action)),
        }
        Ok(None)
    }

    pub(super) fn show_campaign(&mut self) -> io::Result<()> {
        if self.logic.network_client {
            self.ui.show_info("@map.multiplayer");
            return Ok(());
        }
        let view = CampaignView {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            tree: &self.tech_tree,
            bundle: &self.ui.bundle,
        };
        self.ui
            .planet_dialog
            .prepare_loadouts(&view, &self.content, &mut self.waves)
            .map_err(io::Error::other)?;
        if let Some(sector) = self.logic.state.rules.sector {
            self.ui.settings.settings.put(
                "lastplanet",
                SettingValue::String(self.planets.all[sector.planet as usize].name.clone()),
            );
        }
        let announced = self
            .ui
            .planet_dialog
            .show(
                &view,
                &self.ui.settings.settings,
                self.universe.secondsf(self.logic.network_client),
            )
            .map_err(io::Error::other)?;
        if !self.ui.planet_dialog.campaign_choice
            && self.ui.planet_dialog.had_serpulo_remaps
            && self.ui.settings.settings.get_bool_once("serpulo-remaps-notice")
        {
            self.post_native(|app| {
                app.ui.error_message.show_serpulo_rework();
                Ok(())
            });
        }
        self.native_campaign.listener = None;
        for key in announced {
            let planet = &mut self.planets.all[key.planet as usize];
            let sector = &mut planet.sectors[key.id as usize];
            sector.info.shown = true;
            sector.save_info(
                &planet.unlockable.mappable.name,
                &mut self.ui.settings.settings,
                &self.content,
                &self.logic.world.blocks,
            )?;
        }
        Ok(())
    }

    fn save_before_campaign_selection(&mut self) {
        if let Some(slot) = self.saves.get_current().map(|slot| slot.id)
            && self.logic.state.is_game()
            && let Err(error) = self.save_game_slot(slot)
        {
            crate::native_log::error!("{error}");
            let message = format!("[accent]{}", self.ui.bundle.resolve("@savefail"));
            self.ui.show_exception(&message, &error);
        }
    }

    pub(super) fn handle_planet_command(&mut self, command: PlanetCommand) -> io::Result<()> {
        match command {
            PlanetCommand::Closed => {
                self.native_campaign.listener = None;
            }
            PlanetCommand::Research => {
                self.ui.research_dialog.show(
                    &CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                    Some(self.ui.planet_dialog.state.planet),
                );
            }
            PlanetCommand::CampaignRules(planet) => {
                self.ui.planet_dialog.campaign_rules.show(planet)
            }
            PlanetCommand::SaveCampaignRules(planet) => {
                self.planets.all[planet as usize].save_rules(&mut self.ui.settings.settings)?;
                if self.logic.state.is_game()
                    && self.logic.state.is_campaign()
                    && self.logic.state.get_planet() == planet
                {
                    mindustry::core::campaign_runtime::apply_campaign_rules(
                        &mut self.logic.world,
                        &mut self.logic.units,
                        &mut self.logic.state,
                        &self.planets.all[planet as usize],
                    )?;
                    mindustry::net::call::set_rules(
                        &mut self.net,
                        &self.logic.state.rules,
                        &self.content,
                        &self.logic.world.blocks,
                    )?;
                }
            }
            PlanetCommand::RememberPlanet(planet) => self.ui.settings.settings.put(
                "lastplanet",
                SettingValue::String(self.planets.all[planet as usize].name.clone()),
            ),
            PlanetCommand::CampaignChosen(_) => {
                self.ui
                    .settings
                    .settings
                    .put("campaignselect", SettingValue::Bool(true));
            }
            PlanetCommand::PlaySector(key) => {
                self.save_before_campaign_selection();
                let view = CampaignView {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    tree: &self.tech_tree,
                    bundle: &self.ui.bundle,
                };
                let sector = view.sector(key);
                if sector.has_base(&self.logic.state) {
                    self.play_campaign_sector(Some(key), key)?;
                    self.ui.planet_dialog.play_completed();
                } else if let Some((from, core)) = self.ui.planet_dialog.launch_setup(sector, &view) {
                    let context = LaunchUiContext {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        registry: &self.content,
                        schematics: &self.schematics,
                        loadouts: &self.loadouts,
                    };
                    self.ui.show_launch_loadout(core, from, key, &context, &mut self.universe)?;
                } else {
                    self.universe.clear_loadout_info(
                        &mut self.ui.settings.settings,
                        self.logic.world.items.len(),
                    );
                    self.play_campaign_sector(Some(key), key)?;
                }
            }
            PlanetCommand::SectorSelected(sector) => {
                if self.ui.planet_dialog.mode != PlanetMode::Select {
                    self.save_before_campaign_selection();
                }
                match self.native_campaign.listener.take().unwrap() {
                    SectorListener::LaunchDestination => {
                        campaign_build_config::set_launch_destination(
                            sector,
                            &self.logic,
                            &mut self.planets,
                        )
                    }
                    SectorListener::Accelerator(building) => {
                        self.launch_campaign_accelerator(building, sector)?
                    }
                }
                self.ui.planet_dialog.play_completed();
            }
            PlanetCommand::ViewSubmission(link) => {
                self.open_url(&link).map_err(|error| io::Error::other(error.to_string()))?;
            }
            PlanetCommand::RenameSector { sector, name } => {
                let planet = &mut self.planets.all[sector.planet as usize];
                planet.sectors[sector.id as usize].set_name(
                    name,
                    &planet.unlockable.mappable.name,
                    &mut self.ui.settings.settings,
                    &self.content,
                    &self.logic.world.blocks,
                )?;
            }
            PlanetCommand::SetSectorIcon {
                sector,
                icon,
                content,
            } => {
                let planet = &mut self.planets.all[sector.planet as usize];
                let sector = &mut planet.sectors[sector.id as usize];
                sector.info.icon = icon;
                sector.info.content_icon = content;
                sector.save_info(
                    &planet.unlockable.mappable.name,
                    &mut self.ui.settings.settings,
                    &self.content,
                    &self.logic.world.blocks,
                )?;
            }
            PlanetCommand::AbandonSector(key) => {
                self.ui.planet_dialog.stats_sector = None;
                let planet = &mut self.planets.all[key.planet as usize];
                let sector = &mut planet.sectors[key.id as usize];
                if sector.is_being_played(&self.logic.state, self.logic.network_client) {
                    self.ui.planet_dialog.play_completed();
                    self.schedule_campaign(7.0, CampaignTask::Abandon);
                } else {
                    sector.info.items.clear();
                    sector.info.has_core = false;
                    sector.info.production.clear();
                    sector.save_info(
                        &planet.unlockable.mappable.name,
                        &mut self.ui.settings.settings,
                        &self.content,
                        &self.logic.world.blocks,
                    )?;
                }
            }
        }
        Ok(())
    }

    fn handle_campaign_building_command(
        &mut self,
        building: BuildingRef,
        command: CampaignBuildConfigCommand,
    ) -> io::Result<()> {
        match command {
            CampaignBuildConfigCommand::ConfigureAccelerator => {
                let command = {
                    let world = &self.logic.world;
                    let source = world.resolve_building_ref(&self.logic.units, &building, None);
                    let config =
                        accelerator_runtime::definition(world, &self.logic.units, &building);
                    let state = accelerator_runtime::state(world, &self.logic.units, &building);
                    campaign_build_config::accelerator_configuration(
                        &config,
                        state,
                        source,
                        &CampaignView {
                            logic: &self.logic,
                            planets: &self.planets,
                            presets: &self.sector_presets,
                            tree: &self.tech_tree,
                            bundle: &self.ui.bundle,
                        },
                    )
                };
                if let Some(command) = command {
                    self.handle_campaign_building_command(building, command)?;
                }
            }
            CampaignBuildConfigCommand::ChooseLaunchDestination { source } => {
                self.ui.planet_dialog.show_select(
                    source,
                    self.universe.secondsf(self.logic.network_client),
                    &CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                );
                self.native_campaign.listener = Some(SectorListener::LaunchDestination);
            }
            CampaignBuildConfigCommand::AcceleratorLaunch { source, candidates } => {
                let events = self.ui.planet_dialog.show_planet_launch(
                    source,
                    candidates,
                    &CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                    &mut self.ui.settings.settings,
                );
                self.native_campaign.listener = Some(SectorListener::Accelerator(building));
                for mut event in events {
                    self.fire_campaign_event(&mut event)?;
                }
                self.fire_native_trigger(Trigger::AcceleratorUse)?;
            }
            CampaignBuildConfigCommand::RedirectExports => {
                let pad =
                    landing_pad::state_for_ref(&self.logic.world, &self.logic.units, &building);
                let Some(item) = pad.config else {
                    return Ok(());
                };
                campaign_build_config::redirect_exports(
                    item,
                    &self.logic,
                    &mut self.planets,
                    &mut self.ui.settings.settings,
                    &self.content,
                )?;
            }
        }
        Ok(())
    }

    fn fire_campaign_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.with_simulation(|logic, services| {
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            frame.fire_event(&mut logic.world, &mut logic.units, event, None, None)
        })
    }

    pub(super) fn fire_native_trigger(&mut self, trigger: Trigger) -> io::Result<()> {
        if trigger == Trigger::NewGame {
            return self.fire_native_control(false);
        }
        self.with_simulation(|logic, services| {
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            frame.fire_trigger(&mut logic.world, &mut logic.units, trigger)
        })
    }

    fn remove_campaign_launch_items(&mut self, from: SectorId, items: &ItemSeq) -> io::Result<()> {
        let core = self
            .logic
            .state
            .teams
            .get(self.logic.state.rules.default_team)
            .and_then(|team| team.core())
            .cloned();
        let capacity = core.as_ref().map(|reference| {
            mindustry::world::blocks::storage::core_lifecycle::core_state_in_world(
                &self.logic.world,
                &self.logic.units,
                reference,
            )
            .storage_capacity
        });
        let live = core
            .as_ref()
            .map(|reference| {
                mindustry::world::building_ref::BuildingRefPartsMut {
                    buildings: &mut self.logic.world.buildings,
                    retired_buildings: &mut self.logic.world.retired_buildings,
                    payloads: &mut self.logic.world.payloads.states,
                    units: &mut self.logic.units.units,
                    block_units: &mut self.logic.units.block_units,
                    retired_units: &mut self.logic.units.retired_units,
                }
                .resolve(reference, None)
            })
            .and_then(|building| building.items.as_mut())
            .map(|items| (items, capacity.unwrap()));
        let planet = &mut self.planets.all[from.planet as usize];
        planet.sectors[from.id as usize].remove_items(
            items,
            &self.logic.state,
            self.logic.network_client,
            live,
            &planet.unlockable.mappable.name,
            &mut self.ui.settings.settings,
            &self.content,
            &self.logic.world.blocks,
        )
    }

    fn launch_campaign_loadout(&mut self, from: SectorId, to: SectorId) -> io::Result<()> {
        let loadout = self
            .universe
            .get_last_loadout(Rc::clone(&self.loadouts.basic_shard));
        let requirements = loadout
            .borrow()
            .requirements(&self.logic.world.blocks, self.logic.world.item_count);
        self.remove_campaign_launch_items(from, &requirements)?;
        let resources = self
            .universe
            .get_launch_resources(&self.ui.settings.settings, &self.content)
            .map_err(io::Error::other)?
            .copy();
        self.remove_campaign_launch_items(from, &resources)?;
        self.fire_campaign_event(&mut SectorLaunchLoadoutEvent {
            sector: to,
            from,
            loadout,
        })?;
        let core = self
            .logic
            .state
            .teams
            .get(self.logic.player_team)
            .and_then(|team| team.core())
            .cloned();
        if let Some(core) =
            core.filter(|_| !self.ui.settings.settings.get_bool("skipcoreanimation"))
        {
            self.ui.planet_dialog.play_completed();
            self.schedule_campaign(5.0, CampaignTask::LaunchFrom { from, to, core });
        } else {
            self.play_campaign_sector(Some(from), to)?;
            self.schedule_campaign(8.0, CampaignTask::HidePlanet);
        }
        Ok(())
    }

    fn show_campaign_core_launch(
        &mut self,
        from: SectorId,
        to: SectorId,
        core: BuildingRef,
    ) -> io::Result<()> {
        let block = self
            .logic
            .world
            .resolve_building_ref(&self.logic.units, &core, None)
            .block
            .clone();
        let duration = {
            let definition = self.logic.world.logistics.definitions[&block.object_id()].borrow();
            let LogisticsBlock::Core(config) = &*definition else {
                unreachable!("Planet launch animation uses the selected canonical CoreBuild")
            };
            config.land_duration
        };
        self.show_launch(core)?;
        self.schedule_campaign(duration - 8.0, CampaignTask::BeginTravel { from, to });
        Ok(())
    }

    fn launch_campaign_accelerator(
        &mut self,
        source: BuildingRef,
        destination: SectorId,
    ) -> io::Result<()> {
        if let Some(task) = accelerator_runtime::prepare_launch(
            &mut self.logic.world,
            &self.logic.state,
            self.logic.network_client,
            source.clone(),
            destination,
        ) {
            let duration =
                accelerator_runtime::launch_duration(&self.logic.world, &self.logic.units, &source);
            self.show_launch(source)?;
            self.schedule_campaign(duration - 6.0, CampaignTask::Accelerator(task));
        }
        Ok(())
    }

    fn schedule_campaign(&mut self, delay: f32, task: CampaignTask) {
        self.run_native_after(delay, move |app| app.run_campaign_task(task));
    }

    /// Source UI.loadAnd makes the loading fragment visible seven ticks before executing Control.
    pub(super) fn play_campaign_sector(
        &mut self,
        origin: Option<SectorId>,
        sector: SectorId,
    ) -> io::Result<()> {
        self.load_and("@loading", move |app| {
            app.execute_campaign_sector(origin, sector)
        });
        Ok(())
    }

    pub(super) fn update_campaign_building_actions(&mut self) {
        let Some(reference) = self.ui.config.campaign_building().cloned() else {
            return;
        };
        let world = &self.logic.world;
        let building = world.resolve_building_ref(&self.logic.units, &reference, None);
        let landing = world
            .logistics
            .definitions
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(&*definition.borrow(), LogisticsBlock::LandingPad(_))
            });
        if !landing {
            return;
        }
        let pad = landing_pad::state_for_ref(world, &self.logic.units, &reference);
        let actions = campaign_build_config::landing_pad_configuration(
            pad,
            building,
            &CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            },
        );
        self.ui.config.set_campaign_actions(&reference, actions);
    }

    fn run_campaign_task(&mut self, task: CampaignTask) -> io::Result<()> {
        match task {
            CampaignTask::HidePlanet => self.ui.planet_dialog.play_completed(),
            CampaignTask::LaunchFrom { from, to, core } => {
                if self.planets.all[from.planet as usize].sectors[from.id as usize]
                    .is_being_played(&self.logic.state, self.logic.network_client)
                {
                    self.show_campaign_core_launch(from, to, core)?;
                } else {
                    self.schedule_campaign(9.0, CampaignTask::ShowLaunch { from, to, core });
                    self.play_campaign_sector(Some(from), from)?;
                }
            }
            CampaignTask::ShowLaunch { from, to, core } => {
                self.show_campaign_core_launch(from, to, core)?
            }
            CampaignTask::BeginTravel { from, to } => self.play_campaign_sector(Some(from), to)?,
            CampaignTask::CorruptedSave => self.ui.show_error_message("@save.corrupted"),
            CampaignTask::Accelerator(task) => {
                let destination = self.with_simulation(|logic, services| {
                    let mut frame = UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    accelerator_runtime::prepare_transition(
                        &mut logic.world,
                        &mut logic.combat,
                        &mut UnitCombatAccess::new(&mut logic.units),
                        &mut frame,
                        &logic.weather.definitions,
                        task,
                    )
                })?;
                self.play_campaign_sector(None, destination)?;
            }
            CampaignTask::Abandon => {
                self.with_simulation(|logic, services| {
                    let cores = logic.state.teams.cores(logic.player_team).to_vec();
                    let mut frame = UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    let mut units = UnitCombatAccess::new(&mut logic.units);
                    for core in cores {
                        mindustry::world::blocks::defense::block_unit_world::kill_building_ref(
                            &mut logic.world,
                            &mut logic.combat,
                            &mut units,
                            &mut frame,
                            &core,
                            None,
                            None,
                        )?;
                    }
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    fn begin_campaign_reload(&mut self, reloader: &mut WorldReloader) -> io::Result<()> {
        if self.with_simulation(|logic, services| {
            reloader.begin_pre_reset_with_services(logic, services)
        })? {
            self.reset_logic()?;
            reloader.begin_post_reset(&mut self.net)?;
        }
        self.logic.network_client = self.net.client();
        self.logic.units.network_client = self.net.client();
        Ok(())
    }

    fn execute_campaign_sector(
        &mut self,
        origin: Option<SectorId>,
        key: SectorId,
    ) -> io::Result<()> {
        if let Some(slot) = self.saves.get_current().map(|slot| slot.id)
            && self.logic.state.is_game()
        {
            self.save_game_slot(slot)?;
            self.saves.reset_save();
        }
        let planet = &self.planets.all[key.planet as usize];
        let sector = &planet.sectors[key.id as usize];
        if let Some(preset) = sector.preset {
            self.sector_presets.all[preset as usize].quiet_unlock(
                &mut mindustry::ctype::RuntimeUnlockContext {
                    state: &self.logic.state,
                    network_client: self.logic.network_client,
                    settings: &mut self.ui.settings.settings,
                    unlocked_event: |_| unreachable!("quietUnlock does not emit UnlockEvent"),
                },
            );
        }
        self.ui.planet_dialog.play_completed();
        planet.set_last_sector(key, &mut self.ui.settings.settings);
        let clear_save = planet.clear_sector_on_lose || planet.campaign_rules.clear_sector_on_lose;
        let slot = sector.save.filter(|_| !clear_save || sector.info.has_core);
        let had_no_core = !sector.info.has_core;
        let mut reloader = WorldReloader::new();
        if let Some(slot) = slot {
            self.begin_campaign_reload(&mut reloader)?;
            let request = self.saves.prepare_slot_load(slot);
            let loaded = self.with_save_runtime(|runtime| {
                runtime.context_sector = Some(key);
                runtime.load(&request.file)
            });
            let meta = match loaded {
                Ok(meta) => meta,
                Err(error) => {
                    crate::native_log::error!("{error}");
                    self.planets.all[key.planet as usize].sectors[key.id as usize].save = None;
                    self.schedule_campaign(10.0, CampaignTask::CorruptedSave);
                    self.delete_game_save(slot)?;
                    self.play_campaign_sector(origin, key)?;
                    return Ok(());
                }
            };
            self.saves.commit_slot_loaded(slot, meta);
            self.saves
                .slot(slot)
                .set_autosave(true, &mut self.ui.settings.settings);
            self.logic.state.rules.sector = Some(key);
            self.logic.state.rules.cloud_color =
                self.planets.all[key.planet as usize].land_cloud_color;
            if self
                .logic
                .state
                .teams
                .cores(self.logic.state.rules.default_team)
                .is_empty()
                || had_no_core
            {
                let sector = &self.planets.all[key.planet as usize].sectors[key.id as usize];
                let preset = sector.preset.map(|id| {
                    let preset = &self.sector_presets.all[id as usize];
                    let map = preset.generator.as_ref().unwrap().map.as_ref().unwrap();
                    (preset.name.as_str(), map.width, map.height)
                });
                let position = sector.info.spawn_position;
                if clear_save
                    || position == 0
                    || !sector.info.sector_data_matches(preset)
                    || self.logic.world.tile_at(position).is_none()
                {
                    self.play_new_campaign_sector(
                        origin,
                        key,
                        &mut reloader,
                        WorldParams::default(),
                        None,
                    )?;
                } else {
                    let retained = self.retain_lost_campaign_sector(key, position)?;
                    self.reset_logic()?;
                    self.play_new_campaign_sector(
                        origin,
                        key,
                        &mut reloader,
                        WorldParams {
                            core_position_override: position,
                            ..WorldParams::default()
                        },
                        Some(retained),
                    )?;
                }
            } else {
                self.campaign_rules_loaded(true)?;
                self.with_simulation(|logic, services| logic.set_state(State::Playing, services))?;
                self.finish_network_reload(&mut reloader)?;
            }
            self.ui.planet_dialog.play_completed();
        } else {
            self.play_new_campaign_sector(
                origin,
                key,
                &mut reloader,
                WorldParams::default(),
                None,
            )?;
        }
        self.map_render_dirty = true;
        self.refresh_minimap()
            .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(())
    }

    fn campaign_rules_loaded(&mut self, from_save: bool) -> io::Result<()> {
        self.with_save_runtime(|runtime| runtime.fire_rules_load(from_save))
    }

    fn play_new_campaign_sector(
        &mut self,
        origin: Option<SectorId>,
        key: SectorId,
        reloader: &mut WorldReloader,
        params: WorldParams,
        retained: Option<RetainedSector>,
    ) -> io::Result<()> {
        self.begin_campaign_reload(reloader)?;
        let visibility = crate::visibility(&self.logic);
        let environment = SectorLoadEnvironment {
            visibility: &visibility,
            advanced_launch_pad_unlocked: crate::advanced_launch_unlocked(&self.logic),
            sun_id: Planets::SUN,
        };
        let mut loader = self.native_campaign.loader.take().unwrap();
        let result = self.with_save_runtime(|runtime| {
            loader.load_sector(runtime, key, &params, &environment,
                &mut |map, logic, registry, hooks, resources| {
                    use mindustry::io::save_runtime::SaveRuntimeHooks;
                    hooks.with_runtime_services(logic, registry, resources, &mut |logic, services| {
                        let default_team = logic.state.rules.default_team;
                        let wave_team = logic.state.rules.wave_team;
                        let mut frame = UnitFrameContext {
                            state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                            players: &mut logic.players, effects: &mut logic.effects, spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                            services,
                        };
                        map.apply_filters(&mut logic.world, &mut logic.combat,
                            &mut mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                            &mut frame, registry, default_team, wave_team, |filter, world, combat, access, frame| {
                            mindustry::world::blocks::logic::runtime::LogicRuntime::run_map_filter(
                                filter, world, &mut *access.world, combat, &mut logic.weather, frame, 1.0,
                            ).map(|_| ()).map_err(|error| error.to_string())
                        }).map_err(io::Error::other)
                    })
                })
        });
        self.native_campaign.loader = Some(loader);
        result?;
        self.logic.state.rules.sector = Some(key);
        let sector = &mut self.planets.all[key.planet as usize].sectors[key.id as usize];
        sector.info.origin = origin;
        sector.info.destination = origin;
        sector.info.attempts = sector.info.attempts.wrapping_add(1);
        if let Some(retained) = retained {
            self.restore_lost_campaign_sector(retained)?;
        }
        mindustry::content::runtime_context::restore_campaign(
            &mut self.logic,
            &self.content,
            &mut self.planets,
            &self.sector_presets,
            &mut self.ui.settings.settings,
            true,
        )?;
        self.campaign_rules_loaded(false)?;
        self.with_simulation(|logic, services| logic.play(services))?;
        self.save_current_game()?;
        self.fire_campaign_event(&mut SectorLaunchEvent { sector: key })?;
        self.fire_native_trigger(Trigger::NewGame)?;
        self.finish_network_reload(reloader)?;
        self.with_simulation(|logic, services| logic.set_state(State::Playing, services))?;
        Ok(())
    }

    fn retain_lost_campaign_sector(
        &mut self,
        key: SectorId,
        position: mindustry::TilePosition,
    ) -> io::Result<RetainedSector> {
        let core = self.planets.all[key.planet as usize].default_core.clone();
        self.with_simulation(|logic, services| {
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            let team = frame.state.rules.default_team;
            let mut access = UnitCombatAccess::new(&mut logic.units);
            logic.world.set_block_ref(
                position >> 16,
                position as i16 as i32,
                core,
                team,
                0,
                &mut logic.combat,
                &mut access,
                &mut frame,
            )?;
            mindustry::maps::sector_damage::SectorDamage::apply(
                &mut logic.world,
                &mut logic.combat,
                &mut access,
                &mut frame,
                1.0,
            )?;
            let plans = frame
                .state
                .teams
                .get(team)
                .unwrap()
                .plans
                .borrow()
                .iter()
                .cloned()
                .collect();
            let buildings = frame.state.teams.get(team).unwrap().buildings().to_vec();
            let derelicts = frame
                .state
                .teams
                .get(mindustry::game::team::DERELICT)
                .unwrap()
                .buildings()
                .to_vec();
            let buildings = buildings
                .iter()
                .map(|id| logic.world.buildings[id].object_ref())
                .collect();
            let derelicts = derelicts
                .iter()
                .map(|id| logic.world.buildings[id].object_ref())
                .collect();
            Ok(RetainedSector {
                buildings,
                derelicts,
                plans,
            })
        })
    }

    fn restore_lost_campaign_sector(&mut self, retained: RetainedSector) -> io::Result<()> {
        self.with_simulation(|logic, services| {
            use mindustry::{
                game::team::DERELICT,
                world::{blocks::power::PowerGraph, build::Build},
            };
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            let generated: Vec<_> = frame
                .state
                .teams
                .get(DERELICT)
                .unwrap()
                .buildings()
                .iter()
                .map(|id| logic.world.buildings[id].object_ref())
                .collect();
            let mut access = UnitCombatAccess::new(&mut logic.units);
            for reference in generated {
                let building = logic
                    .world
                    .resolve_building_ref(access.world, &reference, None);
                let (x, y) = (building.tile_x(), building.tile_y());
                logic.world.set_block(
                    x,
                    y,
                    Blocks::AIR,
                    DERELICT,
                    0,
                    &mut logic.combat,
                    &mut access,
                    &mut frame,
                )?;
            }
            for reference in retained.derelicts {
                let building = logic
                    .world
                    .resolve_building_ref(access.world, &reference, None);
                let (x, y, block, rotation) = (
                    building.tile_x(),
                    building.tile_y(),
                    building.block.clone(),
                    building.rotation,
                );
                let valid = {
                    let visibility =
                        mindustry::core::logic::frame_build_visibility(&logic.world, &frame);
                    let environment = mindustry::core::logic::frame_build_environment(
                        &logic.world,
                        &frame,
                        &visibility,
                    );
                    logic
                        .world
                        .tile(x, y)
                        .is_some_and(|tile| tile.build.is_none())
                        && Build::valid_place(
                            &environment.context(&logic.world, access.world),
                            &block,
                            DERELICT,
                            x,
                            y,
                            rotation,
                            false,
                            false,
                        )
                };
                if valid {
                    logic.world.set_block_from_ref(
                        x,
                        y,
                        block,
                        DERELICT,
                        rotation,
                        &reference,
                        &mut logic.combat,
                        &mut access,
                        &mut frame,
                    )?;
                }
            }
            for reference in &retained.buildings {
                let building = logic
                    .world
                    .resolve_building_ref_mut(access.world, reference, None);
                if let Some(power) = &mut building.power {
                    let graph = PowerGraph::new();
                    power.graph = graph.id();
                    power.links.clear();
                    logic.world.logistics.graphs.insert(graph.id(), graph);
                }
            }
            // Control retains the original building array and updates only
            // those objects still valid after the restoration callbacks.
            for reference in &retained.buildings {
                let building = logic
                    .world
                    .resolve_building_ref(access.world, reference, None);
                let (x, y, block, rotation) = (
                    building.tile_x(),
                    building.tile_y(),
                    building.block.clone(),
                    building.rotation,
                );
                let valid = {
                    let visibility =
                        mindustry::core::logic::frame_build_visibility(&logic.world, &frame);
                    let environment = mindustry::core::logic::frame_build_environment(
                        &logic.world,
                        &frame,
                        &visibility,
                    );
                    logic
                        .world
                        .tile(x, y)
                        .is_some_and(|tile| tile.build.is_none())
                        && Build::valid_place(
                            &environment.context(&logic.world, access.world),
                            &block,
                            frame.state.rules.default_team,
                            x,
                            y,
                            rotation,
                            false,
                            false,
                        )
                };
                if valid {
                    let visibility =
                        mindustry::core::logic::frame_build_visibility(&logic.world, &frame);
                    let environment = mindustry::core::logic::frame_build_environment(
                        &logic.world,
                        &frame,
                        &visibility,
                    );
                    mindustry::game::building_events::add_plan_ref(
                        &logic.world,
                        &environment,
                        access.world,
                        reference,
                        false,
                        true,
                    )
                    .map_err(io::Error::other)?;
                    let id = logic
                        .world
                        .set_block_from_ref(
                            x,
                            y,
                            block,
                            frame.state.rules.default_team,
                            rotation,
                            reference,
                            &mut logic.combat,
                            &mut access,
                            &mut frame,
                        )?
                        .unwrap();
                    mindustry::world::blocks::defense::block_unit_world::change_team(
                        &mut logic.world,
                        &mut logic.combat,
                        access.world,
                        &mut frame,
                        reference,
                        DERELICT,
                        true,
                        None,
                        None,
                    )?;
                    logic.world.dropped_payload(id).map_err(io::Error::other)?;
                }
            }
            for reference in retained.buildings {
                let building = logic
                    .world
                    .resolve_building_ref(access.world, &reference, None);
                if logic.world.building_is_valid(building) {
                    logic.world.update_building_proximity_ref(
                        &reference,
                        &mut logic.combat,
                        &mut access,
                        &mut frame,
                    )?;
                }
            }
            let team = frame
                .state
                .teams
                .get(frame.state.rules.default_team)
                .unwrap();
            for plan in retained.plans {
                let keep = {
                    let plan = plan.borrow();
                    !logic
                        .world
                        .build(i32::from(plan.x), i32::from(plan.y))
                        .is_some_and(|building| {
                            building.block == plan.block
                                && building.tile_x() == i32::from(plan.x)
                                && building.tile_y() == i32::from(plan.y)
                                && building.team != frame.state.rules.wave_team
                        })
                };
                if keep {
                    team.plans.borrow_mut().push_back(plan);
                }
            }
            Ok(())
        })
    }
}
