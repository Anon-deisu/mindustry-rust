// Source: core/src/mindustry/core/Logic.java (sectorCapture)
// Source: core/src/mindustry/core/Control.java (GameOverEvent)
// Source: core/src/mindustry/game/Saves.java (saveSector and SaveSlot.save)
use crate::campaign_context::{CampaignEvents, LandingBuildings};
use mindustry::{
    content::{
        TechTree,
        runtime_context::{self, RuntimeTechSaveContext},
    },
    core::{Logic, logic::SectorSaveReason, runtime_context::RuntimeServices},
    game::Saves,
    graphics::g3d::PlanetRenderer,
    input::InputHandler,
    io::{
        SaveOptions, save_io,
        save_runtime::{self, CustomChunks, SaveWriteClient, SaveWriteContext},
    },
    maps::Map,
    modding::{Mods, data_asset_cache::DataAssetCache},
};
use std::{
    collections::BTreeMap,
    io,
    time::{SystemTime, UNIX_EPOCH},
};

/// Control fields not borrowed by the simulation frame. The frame supplies its
/// original services again when a sector is captured or lost.
pub(super) struct CaptureSaveHost<'a> {
    pub saves: &'a mut Saves,
    pub landing_buildings: &'a mut LandingBuildings,
    pub events: &'a mut CampaignEvents,
    pub planet_renderer: &'a mut PlanetRenderer,
    pub tech_tree: &'a TechTree,
    pub asset_cache: &'a mut DataAssetCache,
    pub custom_chunks: &'a mut CustomChunks,
    pub entity_mapping: &'a BTreeMap<i16, String>,
    pub maps: &'a [Map],
    pub build: i32,
    pub mods: &'a Mods,
    pub input: &'a InputHandler,
    pub player_id: mindustry::EntityId,
}

impl CaptureSaveHost<'_> {
    pub(super) fn save(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
        reason: SectorSaveReason,
    ) -> io::Result<()> {
        let id = match reason {
            SectorSaveReason::Captured => {
                let key = logic.state.rules.sector.unwrap();
                self.saves.prepare_sector_save(
                    &mut services.planets[key.planet as usize].sectors[key.id as usize],
                    services.settings,
                    services.registry,
                )
            }
            SectorSaveReason::Lost => match self.saves.get_current() {
                Some(slot) => slot.id,
                None => return Ok(()),
            },
        };
        let request = self.saves.prepare_slot_save(id);
        save_runtime::save_file_with(&request.file, || {
            save_runtime::write_file_with(&request.file, |output| {
                crate::campaign_context::save_write_in_frame(
                    logic,
                    services,
                    self.landing_buildings,
                    self.events,
                )?;
                save_io::write_header(output)?;
                if logic.state.is_campaign() {
                    crate::campaign_context::prepare_campaign_save(
                        logic,
                        services.registry,
                        services.planets,
                        services.presets,
                        services.settings,
                        self.planet_renderer,
                    )?;
                }
                runtime_context::flush_tech_nodes(
                    self.tech_tree,
                    &mut RuntimeTechSaveContext {
                        world: &logic.world,
                        units: &logic.units,
                        weathers: &logic.weather.definitions,
                        planets: services.planets,
                        presets: services.presets,
                        settings: services.settings,
                    },
                );
                let mods = self.mods.mod_strings();
                let sector_preset_name = logic
                    .state
                    .rules
                    .sector
                    .and_then(|sector| {
                        services.planets[sector.planet as usize].sectors[sector.id as usize].preset
                    })
                    .map(|id| services.presets[id as usize].name.as_str());
                save_runtime::write_save_regions(
                    output,
                    logic,
                    &mut SaveWriteContext {
                        registry: services.registry,
                        asset_cache: self.asset_cache,
                        custom_chunks: self.custom_chunks,
                        entity_mapping: self.entity_mapping,
                        now_ms: SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap()
                            .as_millis() as i64,
                        playtime: self.saves.get_total_playtime(),
                        build: self.build,
                        mods: &mods,
                        sector_preset_name,
                        client: Some(SaveWriteClient {
                            player_id: self.player_id,
                            controlled_type: self.input.controlled_type,
                            control_groups: &self.input.control_groups,
                        }),
                    },
                    &SaveOptions::default(),
                )
            })
        })?;
        let meta = save_io::get_meta_file(&request.file, services.registry, Some(self.maps))?;
        self.saves
            .commit_slot_saved(request, meta, logic.state.is_game());
        if reason == SectorSaveReason::Captured {
            self.saves.commit_sector_save(id, services.settings);
        }
        Ok(())
    }
}

impl crate::Application {
    pub(super) fn update_simulation_with_capture_save(&mut self, delta: f32) -> io::Result<()> {
        if self.logic.state.is_playing() {
            self.sample_logic_control();
        }
        let size = self.native.as_ref().unwrap().window.inner_size();
        let effect_viewport = self.camera.view(size.width, size.height);
        if let Some(scripts) = &self.scripts {
            scripts.event_hub().set_graphics_view(effect_viewport, [size.width, size.height]);
        }
        let mouse = self.camera.world_point(self.input.pointer, size.width, size.height);
        self.logic.script_mouse_world = Some((mouse[0], mouse[1]));
        let (regions, minimap) = self
            .native
            .as_mut()
            .unwrap()
            .renderer
            .runtime_region_parts();
        let mut services = RuntimeServices {
            announcements: Some(self.ui.announcements.clone()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                icons: regions.content_icons,
            }),
            events: self.simulation_events.clone(),
            script_runtime: self.scripts.as_mut(),
            script_bundle: Some(&self.ui.bundle),
            net: &mut self.net,
            net_server: &mut self.net_server,
            net_client: Some(&mut self.net_client),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            registry: &self.content,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.menu.console_shown(),
                username: &self.os_username,
            },
            regions: Some(&regions),
            blocks: Some(&mut self.blocks),
            fog_renderer: Some(&mut self.fog_renderer),
            minimap: Some(minimap),
            player_units: &mut self.player_units,
            local_player_id: Some(self.local_player_id),
            command_selection: Some(self.desktop_input.handler.command_units.clone()),
            headless: false,
            effect_viewport: Some(effect_viewport),
        };
        let mut host = CaptureSaveHost {
            saves: &mut self.saves,
            landing_buildings: &mut self.landing_buildings,
            events: &mut self.campaign_events,
            planet_renderer: &mut self.planet_renderer,
            tech_tree: &self.tech_tree,
            asset_cache: &mut self.asset_cache,
            custom_chunks: &mut self.custom_chunks,
            entity_mapping: &self.entity_mapping,
            maps: &self.ui.custom.list.maps,
            build: self.version.build,
            mods: &self.mods,
            input: &self.desktop_input.handler,
            player_id: self.local_player_id,
        };
        self.logic.begin_update(&mut services)?;
        self.logic.update_simulation(
            delta,
            &mut services,
            Some(&mut |logic, services, reason| host.save(logic, services, reason)),
        )
    }
}
