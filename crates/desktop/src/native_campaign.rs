// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/PlanetDialog.java
// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/ResearchDialog.java
// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/LaunchLoadoutDialog.java
// Source: reference/Mindustry/core/src/mindustry/core/Control.java
// Source: reference/Mindustry/core/src/mindustry/core/UI.java (loadAnd)
//! Native campaign commands borrow the application's one simulation and persistence graph.
use mindustry::{
    ai::BaseRegistry,
    arc::settings::SettingValue,
    content::{Blocks, Loadouts, Planets},
    core::{
        State,
        runtime_context::UnitFrameContext,
        sector_loader::{SectorLoadEnvironment, SectorLoader},
    },
    entities::UnitCombatAccess,
    game::saves::SaveBackend,
    game::{
        SchematicBlockKind,
        event_type::{
            PlayEvent, ResetEvent, SectorLaunchEvent, SectorLaunchLoadoutEvent, Trigger, WaveEvent,
        },
    },
    net::world_reloader::WorldReloader,
    type_::{ItemSeq, SectorId},
    ui::{
        LaunchUiContext, UiAction,
        dialogs::{
            campaign_build_config::{self, CampaignBuildConfigCommand},
            launch_loadout_dialog::{LaunchLoadoutCommand, launch_core},
            paused_dialog::PauseCommand,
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
            storage::core_lifecycle::core_state_in_world,
        },
    },
};
use std::{
    cell::{Cell, RefCell},
    io,
    rc::Rc,
    time::{Duration, Instant},
};

enum SectorListener {
    LaunchDestination,
    Accelerator(BuildingRef),
}

enum CampaignTask {
    Play {
        origin: Option<SectorId>,
        sector: SectorId,
    },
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

struct TimedCampaignTask {
    execute_at: Instant,
    task: CampaignTask,
}

#[derive(Default)]
pub(super) struct NativeCampaignState {
    pub(super) loader: Option<SectorLoader>,
    tasks: Vec<TimedCampaignTask>,
    listener: Option<SectorListener>,
    high_score: Rc<Cell<bool>>,
    pub(super) binding_handled: bool,
    pub(super) binding_closed_this_frame: bool,
    pub(super) had_serpulo_remaps: bool,
}

struct RetainedSector {
    buildings: Vec<BuildingRef>,
    derelicts: Vec<BuildingRef>,
    plans: Vec<mindustry::game::teams::BlockPlanRef>,
}

impl super::Application {
    pub(super) fn initialize_native_campaign(&mut self) -> io::Result<()> {
        // PlanetDialog reads lastplanet once. The first campaign choice only writes campaignselect.
        let last_planet = self.ui.settings.settings.get_string_or("lastplanet", "serpulo");
        self.ui.planet_dialog.state.planet = self.planets.all.iter()
            .find(|planet| planet.name == last_planet)
            .map_or(Planets::SERPULO, |planet| planet.id());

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
        self.simulation_events
            .on(&mindustry::arc::events::EventListener::<
                mindustry::core::simulation_events::SimulationEvents,
                PlayEvent,
            >::new(|events, context, _| {
                let local = context.local_player_id.unwrap();
                let players: Vec<_> = context
                    .players
                    .iter_group()
                    .map(|player| player.id)
                    .collect();
                let team = mindustry::core::net_server::NetServer::assign_team_parts(
                    context.world,
                    context.state,
                    context.players,
                    Some(local),
                    &players,
                )?;
                context.players.player_mut(local).set_team(
                    team,
                    context.world,
                    context.units.world,
                );
                context.players.add(local);
                context.set_state(events, State::Playing)
            }));
        self.initialize_campaign_capture_listener();
        let mut bases = BaseRegistry::new();
        bases.load(
            &self.config.assets,
            &self.logic.world,
            &self.logic.units,
            &self.content,
            |reference| SchematicBlockKind::for_block(self.logic.world.resolve_block(reference)),
            &|key| mindustry::content::runtime_context::read_tech_node(
                &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                &self.planets.all, &self.sector_presets.all, key,
            ),
        )?;
        // These are the same schematic objects, not a second loadout library.
        let loadouts = Loadouts {
            basic_shard: Rc::clone(&self.loadouts.basic_shard),
            basic_foundation: Rc::clone(&self.loadouts.basic_foundation),
            basic_nucleus: Rc::clone(&self.loadouts.basic_nucleus),
            basic_bastion: Rc::clone(&self.loadouts.basic_bastion),
        };
        self.native_campaign.loader = Some(SectorLoader::new(
            &self.planets.all,
            Rc::new(RefCell::new(bases)),
            loadouts,
        ));
        Ok(())
    }

    pub(super) fn campaign_high_score(&self) -> bool {
        self.native_campaign.high_score.get()
    }

    // PausedDialog reads the current preset's localized objective description.
    pub(super) fn campaign_objective_description(&self) -> Option<&str> {
        let sector = self.logic.state.rules.borrow().sector?;
        let preset = self.planets.all[sector.planet as usize].sectors[sector.id as usize]
            .borrow().preset?;
        self.sector_presets.all[preset as usize].description.as_deref()
    }

    pub(super) fn handle_native_campaign_action(
        &mut self,
        action: UiAction,
    ) -> io::Result<Option<UiAction>> {
        match action {
            UiAction::PauseCommand(
                mindustry::ui::dialogs::paused_dialog::PauseCommand::AbandonSector,
            ) => {
                let sector = self.logic.state.rules.borrow().sector.unwrap();
                self.handle_planet_command(PlanetCommand::AbandonSector(sector))?;
            }
            UiAction::PauseCommand(PauseCommand::SavePlanetStats) => {
                // PausedDialog.shown saves the active campaign planet before
                // any pause-menu command, independently of SaveWriteEvent.
                let planet = self.logic.state.get_planet();
                self.planets.all[planet as usize].save_stats(
                    &self.planets.all,
                    &mut self.ui.settings.settings,
                    &self.content,
                    &self.logic.world.blocks,
                )?;
            }
            UiAction::Campaign => self.show_campaign()?,
            UiAction::PauseCommand(PauseCommand::Research) => self.show_campaign_research(),
            UiAction::PauseCommand(PauseCommand::PlanetMap) => self.show_campaign()?,
            UiAction::PauseCommand(PauseCommand::Objective) => {
                let description = self.campaign_objective_description().unwrap().to_owned();
                self.ui.full_text.show("@objective", description);
            }
            UiAction::PlanetCommand(command) => self.handle_planet_command(command)?,
            UiAction::ResearchCommand(command) => match command {
                ResearchCommand::Database => {
                    self.ui.minimapfrag.hide();
                    self.ui.planet_dialog.setup();
                    return Ok(Some(UiAction::Database));
                }
                ResearchCommand::ContentInfo(content) => {
                    return Ok(Some(UiAction::ShowContentInfo(content)));
                }
                ResearchCommand::Closed => {
                    self.ui.minimapfrag.hide();
                    self.ui.planet_dialog.setup();
                }
                ResearchCommand::Spend(node) => {
                    let outcome = research_dialog::spend(
                        &mut self.ui.research_dialog,
                        node,
                        &self.tech_tree,
                        &mut self.logic,
                        &self.planets,
                        &self.sector_presets,
                        &mut self.ui.settings.settings,
                        &self.content,
                        &self.ui.bundle,
                    )?;
                    let researched = self.tech_tree.reference(node);
                    if outcome.complete {
                        let mut next = Some(researched.clone());
                        while let Some(current) = next {
                            if let Some(mut event) = research_dialog::unlock_node(
                                &current,
                                &self.logic,
                                &self.planets,
                                &self.sector_presets,
                                &mut self.ui.settings.settings,
                            ) {
                                self.fire_campaign_event(&mut event)?;
                            }
                            next = current.borrow().parent.map(|id| self.tech_tree.reference(id));
                        }
                        self.ui.research_dialog.rebuild_after_unlock(&CampaignView {
                            logic: &self.logic,
                            planets: &self.planets,
                            presets: &self.sector_presets,
                            tree: &self.tech_tree,
                            bundle: &self.ui.bundle,
                        });
                        if let Some(audio) = &mut self.audio {
                            audio.play_ui("uiUnlock");
                        }
                        let mut event = mindustry::game::event_type::ResearchEvent::new(
                            researched.borrow().content.clone(),
                        );
                        self.fire_campaign_event(&mut event)?;
                    }
                    // View.spend saves the original node after synchronous unlock/research listeners.
                    researched.save(&mut mindustry::content::runtime_context::RuntimeTechSaveContext {
                        world: &self.logic.world,
                        units: &self.logic.units,
                        weathers: &self.logic.weather.definitions,
                        planets: &self.planets.all,
                        presets: &self.sector_presets.all,
                        settings: &mut self.ui.settings.settings,
                    });
                    self.ui.research_dialog.finish_spend(
                        &CampaignView {
                            logic: &self.logic,
                            planets: &self.planets,
                            presets: &self.sector_presets,
                            tree: &self.tech_tree,
                            bundle: &self.ui.bundle,
                        },
                        node,
                        outcome,
                    );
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

    fn campaign_map_shown(&mut self) {
        self.ui.minimapfrag.hide();
        let dialog = &mut self.ui.planet_dialog;
        dialog.rework_notice = !dialog.campaign_choice
            && self.native_campaign.had_serpulo_remaps
            && self.ui.settings.settings.get_bool_once("serpulo-remaps-notice");
    }

    pub(super) fn show_campaign(&mut self) -> io::Result<()> {
        if self.logic.network_client {
            self.ui.show_info("@map.multiplayer");
            return Ok(());
        }
        // PlanetDialog.show remembers the planet of the running sector before
        // looking at that planet's last sector.
        if let Some(sector) = self.logic.state.get_sector() {
            self.handle_planet_command(PlanetCommand::RememberPlanet(sector.planet))?;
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
            .prepare_loadouts(&view, &self.content, &mut self.waves, mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer))
            .map_err(io::Error::other)?;
        let announced = self
            .ui
            .planet_dialog
            .show(&view, &self.ui.settings.settings)
            .map_err(io::Error::other)?;
        self.campaign_map_shown();
        self.native_campaign.listener = None;
        for key in announced {
            let planet = &mut self.planets.all[key.planet as usize];
            let mut sector_borrow = planet.sectors[key.id as usize].borrow_mut();
            let sector = &mut *sector_borrow;
            sector.info.borrow_mut().shown = true;
            sector.save_info(
                &planet.unlockable.mappable.name,
                &mut self.ui.settings.settings,
                &self.content,
                &self.logic.world.blocks, &self.logic.world.items
            )?;
        }
        Ok(())
    }

    pub(super) fn show_campaign_research(&mut self) {
        // ResearchDialog.shown prefers an open planet map, then the active sector.
        let preferred_planet = self.ui.planet_dialog.shown
            .then_some(self.ui.planet_dialog.state.planet);
        self.ui.research_dialog.show(
            &CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            },
            preferred_planet,
            self.input.pointer,
        );
    }

    fn save_before_campaign_selection(&mut self) {
        if let Some(slot) = self.saves.get_current().filter(|_| self.logic.state.is_game()) {
            if let Err(error) = self.save_game_slot(slot.id) {
                eprintln!("{error}");
                let title = format!("[accent]{}", self.ui.bundle.resolve("@savefail"));
                self.ui.show_exception(&title, &error);
            }
        }
    }

    fn handle_planet_command(&mut self, command: PlanetCommand) -> io::Result<()> {
        match command {
            PlanetCommand::Closed => {
                self.native_campaign.listener = None;
            }
            PlanetCommand::Research => self.show_campaign_research(),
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
                        &self.logic.state.rules.borrow(),
                        &self.content,
                        &self.logic.world.blocks,
                        &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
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
            PlanetCommand::ConfigureLaunch { to } => {
                self.save_before_campaign_selection();
                let launch = self.ui.planet_dialog.launch_configuration(to, &CampaignView {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    tree: &self.tech_tree,
                    bundle: &self.ui.bundle,
                });
                let Some((from, core)) = launch else {
                    self.universe.clear_loadout_info(
                        &mut self.ui.settings.settings,
                        self.logic.world.items.len(),
                    );
                    return self.play_campaign_sector_from_self(to);
                };
                let core = if self.logic.world.logistics.definitions.get(&core.object_id())
                    .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
                {
                    core
                } else {
                    self.planets.all[from.planet as usize].default_core.clone()
                };
                let context = LaunchUiContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    tree: &self.tech_tree,
                    registry: &self.content,
                    schematics: &self.schematics,
                    loadouts: &self.loadouts,
                };
                self.ui
                    .show_launch_loadout(core, from, to, &context, &mut self.universe)?;
            }
            PlanetCommand::PlaySector { sector, from } => {
                self.save_before_campaign_selection();
                self.play_campaign_sector(from.or(Some(sector)), sector)?;
                self.ui.planet_dialog.play_completed();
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
            PlanetCommand::RenameSector { sector, name } => {
                let planet = &mut self.planets.all[sector.planet as usize];
                planet.sectors[sector.id as usize].borrow_mut().set_name(
                    name,
                    &planet.unlockable.mappable.name,
                    &mut self.ui.settings.settings,
                    &self.content,
                    &self.logic.world.blocks, &self.logic.world.items
                )?;
            }
            PlanetCommand::SetSectorIcon {
                sector,
                icon,
                content,
            } => {
                let planet = &mut self.planets.all[sector.planet as usize];
                let mut sector_borrow = planet.sectors[sector.id as usize].borrow_mut();
                let sector = &mut *sector_borrow;
                {
                    let mut info = sector.info.borrow_mut();
                    info.icon = icon;
                    info.content_icon = content;
                }
                sector.save_info(
                    &planet.unlockable.mappable.name,
                    &mut self.ui.settings.settings,
                    &self.content,
                    &self.logic.world.blocks, &self.logic.world.items
                )?;
            }
            PlanetCommand::AbandonSector(key) => {
                let planet = &mut self.planets.all[key.planet as usize];
                let mut sector_borrow = planet.sectors[key.id as usize].borrow_mut();
                let sector = &mut *sector_borrow;
                if sector.is_being_played(&self.logic.state, self.logic.network_client) {
                    drop(sector_borrow);
                    self.ui.planet_dialog.play_completed();
                    self.schedule_campaign(7.0, CampaignTask::Abandon);
                } else {
                    {
                        let mut info = sector.info.borrow_mut();
                        info.items.borrow_mut().clear();
                        info.has_core = false;
                        info.production.clear();
                    }
                    sector.save_info(
                        &planet.unlockable.mappable.name,
                        &mut self.ui.settings.settings,
                        &self.content,
                        &self.logic.world.blocks, &self.logic.world.items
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
                    let config = accelerator_runtime::definition(world, &self.logic.units, &building);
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
                    &CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                );
                self.campaign_map_shown();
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
                self.campaign_map_shown();
                self.native_campaign.listener = Some(SectorListener::Accelerator(building));
                for mut event in events {
                    self.fire_campaign_event(&mut event)?;
                }
                self.fire_campaign_trigger(Trigger::AcceleratorUse)?;
            }
            CampaignBuildConfigCommand::RedirectExports => {
                let pad = landing_pad::state_for_ref(&self.logic.world, &self.logic.units, &building);
                let Some(item) = pad.config.as_ref() else {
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

    pub(super) fn fire_campaign_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.with_simulation(|logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            frame.fire_event(&mut logic.world, &mut logic.units, &mut logic.combat, event, None, None)
        })
    }

    fn fire_campaign_trigger(&mut self, trigger: Trigger) -> io::Result<()> {
        if trigger == Trigger::NewGame { return self.fire_native_control(false); }
        self.with_simulation(|logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            frame.fire_trigger(&mut logic.world, &mut logic.units, &mut logic.combat, trigger)
        })
    }

    fn remove_campaign_launch_items(&mut self, from: SectorId, items: &ItemSeq) -> io::Result<()> {
        let planet = &self.planets.all[from.planet as usize];
        let mut source = planet.sectors[from.id as usize].borrow_mut();
        let mut live = launch_core(&self.logic, &source).map(|core| {
            let world = &self.logic.world;
            let units = &self.logic.units;
            let capacity = core_state_in_world(world, units, core).storage_capacity;
            let storage = world.resolve_building_ref(units, core, None).items.as_ref().unwrap().share();
            (storage, capacity)
        });
        source.remove_items(
            items,
            &self.logic.state,
            self.logic.network_client,
            live.as_mut().map(|(storage, capacity)| (storage, *capacity)),
            &planet.unlockable.mappable.name,
            &mut self.ui.settings.settings,
            &self.content,
            &self.logic.world.blocks,
            &self.logic.world.items,
        )
    }

    fn launch_campaign_loadout(&mut self, from: SectorId, to: SectorId) -> io::Result<()> {
        let loadout = self
            .universe
            .get_last_loadout(Rc::clone(&self.loadouts.basic_shard));
        let requirements = loadout
            .borrow()
            .requirements(&self.logic.world.blocks, &self.logic.world.items);
        self.remove_campaign_launch_items(from, &requirements)?;
        let resources = self
            .universe
            .get_launch_resources(&self.ui.settings.settings, &self.logic.world.items)
            .map_err(io::Error::other)?
            .copy();
        self.remove_campaign_launch_items(from, &resources)?;
        let target_sector = self.planets.all[to.planet as usize].sector_ref(to.id);
        let source_sector = self.planets.all[from.planet as usize].sector_ref(from.id);
        self.fire_campaign_event(&mut SectorLaunchLoadoutEvent::new(target_sector, source_sector, loadout))?;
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
            .block.clone();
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
        self.native_campaign.tasks.push(TimedCampaignTask {
            execute_at: Instant::now() + Duration::from_millis(((delay / 60.0) * 1000.0) as u64),
            task,
        });
    }

    /// Control.playSector(Sector): the destination is also the launch origin.
    fn play_campaign_sector_from_self(&mut self, sector: SectorId) -> io::Result<()> {
        self.play_campaign_sector(Some(sector), sector)
    }

    /// Source UI.loadAnd makes the loading fragment visible seven ticks before executing Control.
    pub(super) fn play_campaign_sector(
        &mut self,
        origin: Option<SectorId>,
        sector: SectorId,
    ) -> io::Result<()> {
        self.ui.loading.show("@loading");
        self.schedule_campaign(7.0, CampaignTask::Play { origin, sector });
        Ok(())
    }

    fn update_campaign_building_actions(&mut self) {
        let Some(reference) = self.ui.config.campaign_building().cloned() else {
            return;
        };
        let world = &self.logic.world;
        let building = world.resolve_building_ref(&self.logic.units, &reference, None);
        let landing = world.logistics.definitions.get(&building.block.object_id()).is_some_and(|definition| {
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

    /// Run on the application clock, including while a modal dialog pauses simulation.
    pub(super) fn update_native_campaign(&mut self, _delta: f32) -> io::Result<()> {
        self.update_campaign_building_actions();
        let now = Instant::now();
        let mut ready = Vec::new();
        let mut index = 0;
        while index < self.native_campaign.tasks.len() {
            if self.native_campaign.tasks[index].execute_at <= now {
                ready.push(self.native_campaign.tasks.remove(index).task);
            } else {
                index += 1;
            }
        }
        for task in ready {
            match task {
                CampaignTask::Play { origin, sector } => {
                    self.execute_campaign_sector(origin, sector)?;
                    self.ui.loading.hide();
                }
                CampaignTask::HidePlanet => self.ui.planet_dialog.play_completed(),
                CampaignTask::LaunchFrom { from, to, core } => {
                    if self.planets.all[from.planet as usize].sectors[from.id as usize].borrow()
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
                CampaignTask::BeginTravel { from, to } => {
                    self.play_campaign_sector(Some(from), to)?
                }
                CampaignTask::CorruptedSave => self.ui.show_error_message("@save.corrupted"),
                CampaignTask::Accelerator(task) => {
                    let destination = self.with_simulation(|logic, services| {
                        let mut frame = UnitFrameContext {
                            event_owners: mindustry::core::simulation_events::EventOwners::default(),
                            weather: &mut logic.weather,
                            detached_turrets: Vec::new(),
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
                            task,
                        )
                    })?;
                    self.play_campaign_sector_from_self(destination)?;
                }
                CampaignTask::Abandon => {
                    self.with_simulation(|logic, services| {
                        let cores = logic.state.teams.cores(logic.player_team).to_vec();
                        let mut frame = UnitFrameContext {
                            event_owners: mindustry::core::simulation_events::EventOwners::default(),
                            weather: &mut logic.weather,
                            detached_turrets: Vec::new(),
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
        }
        Ok(())
    }

    fn begin_campaign_reload(&mut self, reloader: &mut WorldReloader) -> io::Result<()> {
        if self.net.client() {
            self.net_client.disconnect_no_reset(&mut self.net)?;
        }
        if reloader.begin_pre_reset(&mut self.net, &mut self.logic)? {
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
        if let Some(slot) = self.saves.get_current().filter(|_| self.logic.state.is_game()) {
            self.save_game_slot(slot.id)?;
            self.saves.reset_save();
        }
        let planet = &self.planets.all[key.planet as usize];
        let sector_borrow = planet.sectors[key.id as usize].borrow();
        let sector = &*sector_borrow;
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
        let slot = sector.save.filter(|_| !clear_save || sector.info.borrow().has_core);
        let had_no_core = !sector.info.borrow().has_core;
        drop(sector_borrow);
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
                    eprintln!("{error}");
                    self.planets.all[key.planet as usize].sectors[key.id as usize].borrow_mut().save = None;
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
            self.logic.state.rules.borrow_mut().sector = Some(key);
            self.logic.state.rules.borrow_mut().cloud_color =
                self.planets.all[key.planet as usize].land_cloud_color;
            if self
                .logic
                .state
                .teams
                .cores(self.logic.state.rules.borrow().default_team)
                .is_empty()
                || had_no_core
            {
                let sector_borrow = self.planets.all[key.planet as usize].sectors[key.id as usize].borrow();
                let sector = &*sector_borrow;
                let preset = sector.preset.map(|id| {
                    let preset = &self.sector_presets.all[id as usize];
                    let map = preset.generator.as_ref().unwrap().map.as_ref().unwrap();
                    (preset.name.as_str(), map.width, map.height)
                });
                let position = sector.info.borrow().spawn_position;
                let regenerate = clear_save
                    || position == 0
                    || !sector.info.borrow().sector_data_matches(preset)
                    || self.logic.world.tile_at(position).is_none();
                drop(sector_borrow);
                if regenerate {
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
        self.reset_world_placement();
        self.map_render_dirty = true;
        Ok(())
    }

    fn campaign_rules_loaded(&mut self, from_save: bool) -> io::Result<()> {
        self.with_save_runtime(|runtime| {
            use mindustry::io::save_runtime::SaveRuntimeHooks;
            runtime.asset_runtime.with_map_resources(&mut |resources| {
                runtime.hooks.rules_load_event(runtime.logic, runtime.registry, from_save, resources)
            })
        })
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
                        let default_team = logic.state.rules.borrow().default_team;
                        let wave_team = logic.state.rules.borrow().wave_team;
                        let mut frame = UnitFrameContext {
                            event_owners: mindustry::core::simulation_events::EventOwners::default(),
                            weather: &mut logic.weather,
                            detached_turrets: Vec::new(),
                            state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                            players: &mut logic.players, effects: &mut logic.effects, spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                            services,
                        };
                        map.apply_filters(&mut logic.world, &mut logic.combat,
                            &mut mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                            &mut frame, registry, default_team, wave_team, |filter, world, combat, access, frame| {
                            mindustry::world::blocks::logic::runtime::LogicRuntime::run_map_filter(
                                filter, world, &mut *access.world, combat, frame, 1.0,
                            ).map(|_| ()).map_err(|error| error.to_string())
                        }).map_err(io::Error::other)
                    })
                })
        });
        self.native_campaign.loader = Some(loader);
        result?;
        self.logic.state.rules.borrow_mut().sector = Some(key);
        let mut sector_borrow = self.planets.all[key.planet as usize].sectors[key.id as usize].borrow_mut();
        let sector = &mut *sector_borrow;
        {
            let mut info = sector.info.borrow_mut();
            info.origin = origin;
            info.destination = origin;
            info.attempts = info.attempts.wrapping_add(1);
        }
        drop(sector_borrow);
        if let Some(retained) = retained {
            self.restore_lost_campaign_sector(retained)?;
            // Control.playSector restores these buildings after WorldLoadEvent.
            let world = &self.logic.world;
            let rules = &self.logic.state.rules.borrow();
            let renderer = &mut self.native.as_mut().unwrap().renderer;
            renderer.minimap.update_all(&mindustry::graphics::minimap_renderer::MinimapWorld {
                world,
                rules,
                darkness: &|x, y| crate::map_darkness(world, rules, &self.planets, x, y),
            });
            renderer.flush_minimap_texture().map_err(|error| io::Error::other(error.to_string()))?;
        }
        mindustry::content::runtime_context::restore_campaign(
            &mut self.logic,
            &self.content,
            &mut self.planets,
            &self.sector_presets,
            &mut self.ui.settings.settings,
            true,
            mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                &self.native.as_ref().unwrap().renderer,
            ),
        )?;
        self.campaign_rules_loaded(false)?;
        self.with_simulation(|logic, services| logic.play(services))?;
        self.save_current_game()?;
        let sector = self.planets.all[key.planet as usize].sector_ref(key.id);
        self.fire_campaign_event(&mut SectorLaunchEvent::new(sector))?;
        self.fire_campaign_trigger(Trigger::NewGame)?;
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
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            let team = frame.state.rules.borrow().default_team;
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
            let buildings = buildings.iter()
                .map(|id| logic.world.buildings[id].object_ref()).collect();
            let derelicts = derelicts.iter()
                .map(|id| logic.world.buildings[id].object_ref()).collect();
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
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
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
                let building = logic.world.resolve_building_ref(access.world, &reference, None);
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
                let building = logic.world.resolve_building_ref(access.world, &reference, None);
                let (x, y, block, rotation) = (
                    building.tile_x(), building.tile_y(), building.block.clone(), building.rotation,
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
                let building = logic.world.resolve_building_ref_mut(access.world, reference, None);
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
                let building = logic.world.resolve_building_ref(access.world, reference, None);
                let (x, y, block, rotation) = (
                    building.tile_x(), building.tile_y(), building.block.clone(), building.rotation,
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
                            frame.state.rules.borrow().default_team,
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
                    let default_team = frame.state.rules.borrow().default_team;
                    logic
                        .world
                        .set_block_from_ref(
                            x,
                            y,
                            block,
                            default_team,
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
                    logic.world.dropped_building_ref(
                        &mut access, &mut frame, reference,
                    )?;
                }
            }
            for reference in retained.buildings {
                let building = logic.world.resolve_building_ref(access.world, &reference, None);
                if logic.world.building_is_valid(building) {
                    logic.world.update_building_proximity_ref(
                        &reference, &mut access, &mut frame,
                    );
                }
            }
            let team = frame
                .state
                .teams
                .get(frame.state.rules.borrow().default_team)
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
                                && building.team != frame.state.rules.borrow().wave_team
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
