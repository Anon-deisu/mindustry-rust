// Source: core/src/mindustry/core/Logic.java (sectorCapture)
// Source: core/src/mindustry/game/Saves.java (saveSector and SaveSlot.save)
use crate::campaign_context::{CampaignEvents, LandingBuildings};
use mindustry::{
    content::{TechTree, runtime_context::{self, RuntimeTechSaveContext}},
    core::{Logic, Version, runtime_context::RuntimeServices},
    game::Saves,
    graphics::g3d::PlanetRenderer,
    input::InputHandler,
    io::{
        SaveOptions, save_io,
        save_runtime::{
            self, CustomChunks, SaveWriteClient, SaveWriteContext,
        },
    },
    maps::Map,
    modding::{Mods, data_asset_cache::DataAssetCache},
};
use std::{cell::RefCell, collections::BTreeMap, io, time::{SystemTime, UNIX_EPOCH}};

/// Control fields not borrowed by the simulation frame. The frame supplies its
/// original services again at the synchronous sectorCapture save call site.
pub(super) struct CaptureSaveHost<'a, 'tree> {
    pub modal_pause: &'a mut mindustry::ui::ModalPauseState,
    pub campaign_complete: &'a mut mindustry::ui::dialogs::campaign_complete_dialog::CampaignCompleteDialog,
    pub saves: &'a mut Saves,
    pub landing_buildings: &'a mut LandingBuildings,
    pub events: &'a mut CampaignEvents,
    pub planet_renderer: &'a mut PlanetRenderer,
    pub tech_tree: &'a RefCell<&'tree mut TechTree>,
    pub asset_cache: &'a mut DataAssetCache,
    pub custom_chunks: &'a mut CustomChunks,
    pub entity_mapping: &'a BTreeMap<i16, String>,
    pub maps: &'a [Map],
    pub mods: &'a Mods,
    pub input: &'a InputHandler,
    pub player_id: mindustry::EntityId,
}

impl mindustry::core::campaign_capture::CampaignControlHost for CaptureSaveHost<'_, '_> {
    fn save(&mut self, logic: &mut Logic, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        let key = logic.state.rules.borrow().sector.unwrap();
        let id = self.saves.prepare_sector_save(
            &mut services.planets[key.planet as usize].sectors[key.id as usize].borrow_mut(),
            services.settings,
            services.registry,
        );
        let request = self.saves.prepare_slot_save(id);
        save_runtime::save_file_with(&request.file, || {
            save_runtime::write_file_with(&request.file, || {
                crate::campaign_context::save_write_in_frame(
                    logic, services, self.landing_buildings, self.events,
                )?;
                if logic.state.is_campaign() {
                    crate::campaign_context::prepare_campaign_save(
                        logic, services.registry, services.planets, services.presets,
                        services.settings, self.planet_renderer,
                    )?;
                }
                {
                    let tree = self.tech_tree.borrow();
                    runtime_context::flush_tech_nodes(&**tree, &mut RuntimeTechSaveContext {
                        world: &logic.world,
                        units: &logic.units,
                        weathers: &logic.weather.definitions,
                        planets: services.planets,
                        presets: services.presets,
                        settings: services.settings,
                    });
                }
                let mods = self.mods.mod_strings();
                let sector_preset_name = logic.state.rules.borrow().sector
                    .and_then(|sector| services.planets[sector.planet as usize]
                        .sectors[sector.id as usize].borrow().preset)
                    .map(|id| services.presets[id as usize].name.as_str());
                save_runtime::build_save_document(logic, &mut SaveWriteContext {
                    registry: services.registry,
                    asset_cache: self.asset_cache,
                    custom_chunks: self.custom_chunks,
                    entity_mapping: self.entity_mapping,
                    now_ms: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64,
                    playtime: self.saves.get_total_playtime(),
                    build: Version::custom().build,
                    mods: &mods,
                    sector_preset_name,
                    client: Some(SaveWriteClient {
                        player_id: self.player_id,
                        controlled_type: self.input.controlled_type.clone(),
                        control_groups: &self.input.control_groups,
                    }),
                }, &SaveOptions::default())
            })
        })?;
        let meta = save_io::get_meta(
            &mut save_io::get_stream(&request.file)?, services.registry, Some(self.maps),
            &mindustry::io::json_io::JsonReadContext { building: &|position| logic.world.current_build_ref(position), marker_textures: services.marker_textures, unit_internal: &|reference| logic.units.resolve_unit_type(reference).internal },
        )?;
        self.saves.commit_slot_saved(request, meta, logic.state.is_game());
        self.saves.commit_sector_save(id, services.settings);
        Ok(())
    }
    fn reload_mesh(
        &mut self,
        planet: &mindustry::type_::Planet,
        state: &mindustry::game::GameState,
        presets: &[mindustry::type_::SectorPreset],
        world: &mindustry::core::World,
    ) -> io::Result<()> {
        self.planet_renderer.reload_mesh_async(planet, state, presets, world, false, &world.app_tasks)
    }
    fn show_complete(&mut self, planet: mindustry::ContentId, logic: &mut Logic, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        self.campaign_complete.show(&services.planets[planet as usize], self.saves);
        self.modal_pause.campaign_complete_shown(logic, services)
    }
    fn check_auto_unlocks(&mut self, logic: &mut Logic, services: &mut RuntimeServices<'_>) -> io::Result<()> {
        crate::native_campaign_capture::check_auto_unlocks(self.tech_tree, logic, services)
    }
}

impl crate::Application {
    pub(super) fn update_simulation_with_capture_save(&mut self, delta: f32) -> io::Result<()> {
        self.with_campaign_control_and_tree(|logic, services, host, tree| {
            logic.update(delta, services, Some(host), |logic| {
                logic.collect_retained(&mut **tree.borrow_mut());
            })
        })
    }

    pub(super) fn with_campaign_control<R>(
        &mut self,
        action: impl FnOnce(&mut Logic, &mut RuntimeServices<'_>, &mut dyn mindustry::core::campaign_capture::CampaignControlHost) -> io::Result<R>,
    ) -> io::Result<R> {
        self.with_campaign_control_and_tree(|logic, services, host, _tree| {
            action(logic, services, host)
        })
    }

    fn with_campaign_control_and_tree<R>(
        &mut self,
        action: impl FnOnce(
            &mut Logic,
            &mut RuntimeServices<'_>,
            &mut dyn mindustry::core::campaign_capture::CampaignControlHost,
            &RefCell<&mut TechTree>,
        ) -> io::Result<R>,
    ) -> io::Result<R> {
        let script_mouse_world = self.script_mouse_world();
        let size = self.native.as_ref().unwrap().window.inner_size();
        let effect_viewport = self.camera.view(size.width, size.height);
        self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
        let tech_tree = RefCell::new(&mut self.tech_tree);
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        let mut services = RuntimeServices {
            script_events: self.script_events.clone(),
            script_tech_tree: &tech_tree,
            script_mouse_world,
            sound: Some(&mut sound),
            marker_textures: resources.marker_textures,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            announcements: Some(self.ui.announcements.clone()),
            placement: Some(self.ui.placement.categories_handle()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons,
            }),
            events: self.simulation_events.clone(),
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
                console_shown: self.ui.console.shown(), username: &self.os_username,
            },
            regions: Some(resources.regions),
            blocks: Some(&mut self.blocks),
            fog_renderer: Some(&mut self.fog_renderer),
            minimap: Some(resources.minimap),
            marker_graphics: Some(resources.marker_graphics),
            player_units: &mut self.player_units,
            local_player_id: Some(self.local_player_id),
            command_selection: Some(self.desktop_input.handler.command_units.clone()),
            cutscene: Some(self.desktop_input.handler.cutscene.clone()),
            headless: false,
            effect_viewport: Some(effect_viewport),
        };
        let mut host = CaptureSaveHost {
            modal_pause: &mut self.ui.modal_pause,
            campaign_complete: &mut self.ui.campaign_complete,
            saves: &mut self.saves,
            landing_buildings: &mut self.landing_buildings,
            events: &mut self.campaign_events,
            planet_renderer: &mut self.planet_renderer,
            tech_tree: &tech_tree,
            asset_cache: &mut self.asset_cache,
            custom_chunks: &mut self.custom_chunks,
            entity_mapping: &self.entity_mapping,
            maps: &self.ui.custom.list.maps,
            mods: &self.mods,
            input: &self.desktop_input.handler,
            player_id: self.local_player_id,
        };
        action(&mut self.logic, &mut services, &mut host, &tech_tree)
        })
    }
}
