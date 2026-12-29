// Source: core/src/mindustry/mod/DataPatcher.java (fixContentArrays)
// Source: core/src/mindustry/mod/DataManager.java (reloadPatches)
//! Synchronous editor patch operations over the application's original owners.
use mindustry::{
    content::{Blocks, ContentRegistry},
    core::{
        World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    modding::{
        data::PatchAsset,
        data_manager::DataManager,
        data_patcher::{PatchContext, PatchReport, PatchWorldLifecycle},
    },
    world::TileRef,
};
use std::io;

struct NativePatchWorldLifecycle<F>(F);

impl<F> PatchWorldLifecycle for NativePatchWorldLifecycle<F>
where
    F: FnMut(
        &mut World,
        &mut UnitWorld,
        &mut CombatWorld,
        &mut mindustry::entities::effect::EffectSystem,
        &ContentRegistry,
        &mut mindustry::content::Planets,
        &mut mindustry::content::SectorPresets,
        &TileRef,
    ) -> io::Result<()>,
{
    fn remove_tile(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        effects: &mut mindustry::entities::effect::EffectSystem,
        registry: &ContentRegistry,
        planets: &mut mindustry::content::Planets,
        sector_presets: &mut mindustry::content::SectorPresets,
        tile: &TileRef,
    ) -> io::Result<()> {
        (self.0)(
            world,
            units,
            combat,
            effects,
            registry,
            planets,
            sector_presets,
            tile,
        )
    }
}

impl super::Application {
    /// Returns the actual patch report for the editor asset UI to present.
    pub(super) fn reload_editor_data_patches(
        &mut self,
        patches: Vec<PatchAsset>,
    ) -> io::Result<PatchReport> {
        let report =
            self.with_editor_patch_context(|data, context| data.reload_patches(patches, context))?;
        let added = self
            .logic
            .state
            .data
            .borrow()
            .patcher
            .added_content()
            .to_vec();
        self.load_editor_content_regions(&added)?;
        Ok(report)
    }

    pub(super) fn with_editor_patch_context<T>(
        &mut self,
        action: impl FnOnce(&mut DataManager, &mut PatchContext<'_>) -> Result<T, String>,
    ) -> io::Result<T> {
        let native = self.native.as_mut().unwrap();
        let size = native.window.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        let (regions, minimap) = native.renderer.runtime_region_parts();
        let data = self.logic.state.data.clone();
        let content_array_fix = data.borrow().content_array_fix.clone();
        let planet = self.logic.state.rules.planet;
        let editor = self.ui.editor.shown;
        let local_player_id = self.local_player_id;
        let command_selection = self.desktop_input.handler.command_units.clone();

        // The mutable registry is intentionally absent from these captures.
        // DataPatcher supplies its current restored/declared loader at each
        // synchronous lifecycle operation, after its mutation borrow ends.
        let state = &mut self.logic.state;
        let paths = &mut self.logic.pathfinder;
        let fog = &mut self.logic.fog;
        let players = &mut self.logic.players;
        let effects = &mut self.logic.effects;
        let spawner = &mut self.logic.spawner;
        let unit_physics = &mut self.logic.physics;
        let events = &self.simulation_events;
        let net = &mut self.net;
        let net_server = &mut self.net_server;
        let net_client = &mut self.net_client;
        let universe = &mut self.universe;
        let settings = &mut self.ui.settings.settings;
        let service = &mut self.service;
        let username = &self.os_username;
        let console_shown = self.ui.menu.console_shown();
        let blocks = &mut self.blocks;
        let fog_renderer = &mut self.fog_renderer;
        let player_units = &mut self.player_units;
        let announcements = &self.ui.announcements;
        let bundle = &self.ui.bundle;

        let mut lifecycle = NativePatchWorldLifecycle(
            |world: &mut World,
             units: &mut UnitWorld,
             combat: &mut CombatWorld,
             effects: &mut mindustry::entities::effect::EffectSystem,
             registry: &ContentRegistry,
             planets: &mut mindustry::content::Planets,
             sector_presets: &mut mindustry::content::SectorPresets,
             tile: &TileRef| {
                let mut services = RuntimeServices {
                    announcements: Some(announcements.clone()),
                    announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                        bundle,
                        icons: regions.content_icons,
                    }),
                    events: events.clone(),
                    script_runtime: None,
                    script_bundle: None,
                    net: &mut *net,
                    net_server: &mut *net_server,
                    net_client: Some(&mut *net_client),
                    planets: &mut planets.all,
                    presets: &sector_presets.all,
                    universe: &mut *universe,
                    registry,
                    settings: &mut *settings,
                    service: service.as_mut(),
                    achievement: mindustry::service::AchievementContext {
                        console_shown,
                        username,
                    },
                    regions: Some(&regions),
                    blocks: Some(&mut *blocks),
                    fog_renderer: Some(&mut *fog_renderer),
                    minimap: Some(&mut *minimap),
                    player_units: &mut *player_units,
                    local_player_id: Some(local_player_id),
                    command_selection: Some(command_selection.clone()),
                    headless: false,
                    effect_viewport: Some(viewport),
                };
                let mut frame = UnitFrameContext {
                    state: &mut *state,
                    paths: &mut *paths,
                    fog: &mut *fog,
                    players: &mut *players,
                    effects: &mut *effects,
                    spawner: &mut *spawner,
                    unit_physics: &mut *unit_physics,
                    services: &mut services,
                };
                let air = world.block_ref(Blocks::AIR);
                world.set_block_on_tile(
                    tile,
                    air,
                    mindustry::game::team::DERELICT,
                    0,
                    combat,
                    &mut UnitCombatAccess::new(units),
                    &mut frame,
                    None,
                )?;
                Ok(())
            },
        );
        let mut context = PatchContext {
            world: &mut self.logic.world,
            units: Some(&mut self.logic.units),
            combat: Some(&mut self.logic.combat),
            effects: Some(effects),
            weather: Some(&mut self.logic.weather),
            registry: &mut self.content,
            planets: &mut self.planets,
            sector_presets: &mut self.sector_presets,
            headless: false,
            editor,
            planet: Some(planet),
            world_lifecycle: Some(&mut lifecycle),
            content_array_fix,
        };
        let result = action(&mut data.borrow_mut(), &mut context);
        result.map_err(io::Error::other)
    }
}
