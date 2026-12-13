// Source: core/src/mindustry/mod/DataPatcher.java (fixContentArrays)
// Source: core/src/mindustry/mod/DataManager.java (reloadPatches)
//! Synchronous editor patch operations over the application's original owners.
use mindustry::{
    content::{Blocks, ContentRegistry},
    core::{
        World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    ctype::{ContentRef, ContentType},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    modding::{
        data::AssetRef,
        data_manager::{ContentRegionLoader, DataManager},
        data_patcher::{PatchContext, PatchReport, PatchWorldLifecycle},
    },
    world::TileRef,
};
use std::io;

enum NativeTileMutation {
    Remove,
    Floor(ContentRef),
    Overlay(ContentRef),
}

struct NativePatchWorldLifecycle<F>(F);

impl<F> PatchWorldLifecycle for NativePatchWorldLifecycle<F>
where
    F: FnMut(
        &mut World,
        &mut UnitWorld,
        &mut CombatWorld,
        &mut mindustry::content::Planets,
        &mut mindustry::content::SectorPresets,
        &ContentRegistry,
        &TileRef,
        NativeTileMutation,
    ) -> io::Result<()>,
{
    fn remove_tile(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        planets: &mut mindustry::content::Planets,
        sector_presets: &mut mindustry::content::SectorPresets,
        registry: &ContentRegistry,
        tile: &TileRef,
    ) -> io::Result<()> {
        (self.0)(world, units, combat, planets, sector_presets, registry, tile, NativeTileMutation::Remove)
    }
    fn set_floor(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        planets: &mut mindustry::content::Planets,
        sector_presets: &mut mindustry::content::SectorPresets,
        registry: &ContentRegistry,
        tile: &TileRef,
        floor: ContentRef,
    ) -> io::Result<()> {
        (self.0)(world, units, combat, planets, sector_presets, registry, tile, NativeTileMutation::Floor(floor))
    }
    fn set_overlay(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        planets: &mut mindustry::content::Planets,
        sector_presets: &mut mindustry::content::SectorPresets,
        registry: &ContentRegistry,
        tile: &TileRef,
        overlay: ContentRef,
    ) -> io::Result<()> {
        (self.0)(world, units, combat, planets, sector_presets, registry, tile, NativeTileMutation::Overlay(overlay))
    }
}

impl super::Application {
    /// Returns the actual patch report for the editor asset UI to present.
    pub(super) fn reload_editor_data_patches(
        &mut self,
        patches: Vec<AssetRef>,
    ) -> io::Result<PatchReport> {
        self.with_editor_patch_context(|data, context, load_regions| {
            data.reload_patches(patches, context, load_regions)
        })
    }

    pub(super) fn with_editor_patch_context<T>(
        &mut self,
        action: impl FnOnce(
            &mut DataManager,
            &mut PatchContext<'_>,
            &mut ContentRegionLoader<'_>,
        ) -> Result<T, String>,
    ) -> io::Result<T> {
        let script_mouse_world = self.script_mouse_world();
        let script_events = self.script_events.clone();
        let script_tech_tree = std::cell::RefCell::new(&mut self.tech_tree);
        let console_shown = self.ui.console.shown();
        let native = self.native.as_mut().unwrap();
        let size = native.surface.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        // Atlas loading and tile callbacks borrow the same renderer in separate phases.
        let renderer = std::cell::RefCell::new(&mut native.renderer);
        let linear = self.ui.settings.settings.get_bool("linear");
        let files = &self.file_tree;
        let data = self.logic.state.data.clone();
        let content_array_fix = data.borrow().content_array_fix.clone();
        let planet = self
            .content
            .name(ContentType::Planet, self.logic.state.rules.borrow().planet)
            .map(str::to_owned);
        let editor = self.ui.editor.shown;
        let map_editor = &mut self.ui.editor.editor;
        let local_player_id = self.local_player_id;
        let command_selection = self.input_controller.handler().command_units.clone();
        let cutscene = self.input_controller.handler().cutscene.clone();

        // The mutable registry is intentionally absent from these captures.
        // DataPatcher supplies its current restored/declared loader at each
        // synchronous lifecycle operation, after its mutation borrow ends.
        let state = &mut self.logic.state;
        let paths = &mut self.logic.pathfinder;
        let fog = &mut self.logic.fog;
        let players = &mut self.logic.players;
        let effects = std::cell::RefCell::new(&mut self.logic.effects);
        let effect_reader = |value: &mindustry::io::json_reader::Jval, sounds: &mindustry::modding::declared_assets::EffectSoundContext<'_>, warnings: &mut Vec<String>| {
            mindustry::modding::content_parser::ContentParser::read_effect(
                value, &mut **effects.borrow_mut(), sounds, warnings, false,
            )
        };
        let spawner = &mut self.logic.spawner;
        let unit_physics = &mut self.logic.physics;
        let weather = std::cell::RefCell::new(&mut self.logic.weather);
        let events = &self.simulation_events;
        let net = &mut self.net;
        let net_server = &mut self.net_server;
        let net_client = &mut self.net_client;
        let universe = &mut self.universe;
        let schematics = &mut self.schematics;
        let schematic_errors = &mut self.ui.error_message;
        let settings = &mut self.ui.settings.settings;
        let service = &mut self.service;
        let username = &self.os_username;
        let blocks = &mut self.blocks;
        let fog_renderer = &mut self.fog_renderer;
        let player_units = &mut self.player_units;
        let announcements = &self.ui.announcements;
        let placement = self.ui.placement.categories_handle();
        let bundle = &self.ui.bundle;
        let system_language = self.ui.system_locale.split('_').next().unwrap();
        let mobile = self.ui.menu.platform.mobile;

        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        let mut lifecycle = NativePatchWorldLifecycle(
            |world: &mut World,
             units: &mut UnitWorld,
             combat: &mut CombatWorld,
             planets: &mut mindustry::content::Planets,
             sector_presets: &mut mindustry::content::SectorPresets,
             registry: &ContentRegistry,
             tile: &TileRef,
             mutation: NativeTileMutation| renderer.borrow_mut().with_marker_resources(|resources| {
                let logic_text = mindustry::logic::message_runtime::LogicText {
                    bundle, icons: resources.icons, system_language, mobile,
                };
                let mut services = RuntimeServices {
                    script_events: script_events.clone(),
                    script_tech_tree: &script_tech_tree,
                    script_mouse_world,
                    sound: Some(&mut sound),
                    marker_textures: resources.marker_textures,
                    logic_text,
                    announcements: Some(announcements.clone()),
                    placement: Some(placement.clone()),
                    announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                        bundle,
                        layout: resources.layout, icons: resources.icons,
                    }),
                    events: events.clone(),
                    net: &mut *net,
                    net_server: &mut *net_server,
                    net_client: Some(&mut *net_client),
                    planets: &mut planets.all,
                    presets: &sector_presets.all,
                    universe: &mut *universe,
                    schematics: Some(&mut *schematics),
                    schematic_errors: Some(&mut *schematic_errors),
                    registry,
                    settings: &mut *settings,
                    service: service.as_mut(),
                    achievement: mindustry::service::AchievementContext {
                        console_shown,
                        username,
                    },
                    regions: Some(resources.regions),
                    blocks: Some(&mut *blocks),
                    fog_renderer: Some(&mut *fog_renderer),
                    minimap: Some(&mut *resources.minimap),
                    marker_graphics: Some(&mut *resources.marker_graphics),
                    player_units: &mut *player_units,
                    local_player_id: Some(local_player_id),
                    command_selection: Some(command_selection.clone()),
                    cutscene: Some(cutscene.clone()),
                    headless: false,
                    effect_viewport: Some(viewport),
                };
                let mut weather_owner = weather.borrow_mut();
                let mut effect_owner = effects.borrow_mut();
                let mut frame = UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    weather: &mut **weather_owner,
                    detached_turrets: Vec::new(),
                    state: &mut *state,
                    paths: &mut *paths,
                    fog: &mut *fog,
                    players: &mut *players,
                    effects: &mut **effect_owner,
                    spawner: &mut *spawner,
                    unit_physics: &mut *unit_physics,
                    services: &mut services,
                };
                let mut access = UnitCombatAccess::new(units);
                match mutation {
                    NativeTileMutation::Remove => {
                        let air = world.block_ref(Blocks::AIR);
                        world.set_block_on_tile(
                            tile,
                            air,
                            mindustry::game::team::DERELICT,
                            0,
                            combat,
                            &mut access,
                            &mut frame,
                            None,
                        )?;
                    }
                    NativeTileMutation::Floor(floor) => {
                        if world.resolve_tile(tile).is_editor_tile() {
                            let in_game = frame.state.is_game();
                            mindustry::editor::EditorTile::set_floor_ref(
                                map_editor, world, tile, floor, in_game, &mut access, combat, &mut frame,
                            )?;
                        } else {
                            world.set_floor_on_tile(tile, floor, &mut access, combat, &mut frame, None)?;
                        }
                    }
                    NativeTileMutation::Overlay(overlay) => {
                        if world.resolve_tile(tile).is_editor_tile() {
                            let in_game = frame.state.is_game();
                            mindustry::editor::EditorTile::set_overlay_ref(
                                map_editor, world, tile, overlay, in_game, &mut access, combat, &mut frame,
                            )?;
                        } else {
                            world.set_overlay_on_tile(tile, overlay, &mut access, combat, &mut frame, None)?;
                        }
                    }
                }
                Ok(())
            }),
        );
        let mut context = PatchContext {
            world: &mut self.logic.world,
            units: Some(&mut self.logic.units),
            combat: Some(&mut self.logic.combat),
            planets: &mut self.planets,
            sector_presets: &mut self.sector_presets,
            weather: &weather,
            effects: &effects,
            waves: &mut self.waves,
            registry: &mut self.content,
            headless: false,
            editor,
            planet: planet.as_deref(),
            block_post_init: &mut |block, items, planets| {
                block.post_init(items, &planets.all, mindustry::content::Planets::SUN);
            },
            effect_reader: &effect_reader,
            sounds: self.logic.declared_sounds.clone(),
            world_lifecycle: Some(&mut lifecycle),
            content_array_fix,
        };
        let result = action(&mut data.borrow_mut(), &mut context, &mut |context, target| {
            crate::map_assets_icons::load_content_regions(
                &mut **renderer.borrow_mut(), files, linear, context, target,
            )
        });
        result.map_err(io::Error::other)
    }
}
