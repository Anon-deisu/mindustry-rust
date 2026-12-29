// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/maps/planet/SerpuloPlanetGenerator.java
// Source: core/src/mindustry/graphics/FogRenderer.java
// Source: core/src/mindustry/ui/fragments/{BlockInventoryFragment,PlacementFragment}.java
use crate::native_app_tasks::NativeAppTasks;
use mindustry::{
    EntityId,
    arc::{math::Mathf, settings::Settings},
    content::{
        ContentRegistry, Planets, SectorPresets, TechTree,
        runtime_context::{self, RuntimeTechContext},
    },
    core::{
        Logic,
        net_client::NetClient,
        net_server::NetServer,
        runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
        sector_loader::{CampaignResources, CampaignRuntimeHooks},
        simulation_events::{ActiveGameService, SimulationEventBus},
    },
    game::{
        Rules, Saves, StateChangeEvent, Universe,
        event_type::{DataPatchLoadEvent, RulesLoadEvent},
    },
    graphics::{BlockRenderer, fog_renderer::FogRenderer, g3d::PlanetRenderer, minimap_renderer},
    input::input_handler::InputHandler,
    io::{
        save_runtime::{MapRuntimeResources, SaveClient, SaveClientState, SaveRuntimeHooks},
        save_runtime_meta::MetaWriteHooks,
    },
    maps::generators::PlanetGeneratorRuntime,
    modding::data::Asset,
    net::Net,
    service::AchievementContext,
    type_::{Planet, SectorId, SectorPreset},
    ui::{
        WorldUiReset,
        fragments::{
            block_inventory_fragment::BlockInventoryFragment, placement_fragment::PlacementContext,
        },
    },
};
use std::io;

// Expanding the field borrows here lets event handlers retain disjoint Control fields.
macro_rules! borrow_services {
    ($hooks:ident, $registry:expr, $resources:expr) => {{
        let (regions, minimap, announcement_text) = match $resources {
            Some((regions, minimap, text)) => (Some(regions), Some(minimap), Some(text)),
            None => (None, None, None),
        };
        RuntimeServices {
            announcements: Some($hooks.world_ui.announcements.clone()),
            announcement_text,
            events: $hooks.runtime_events.clone(),
            script_runtime: $hooks.script_runtime.as_deref_mut(),
            script_bundle: announcement_text.map(|text| text.bundle).or($hooks.script_bundle),
            net: &mut *$hooks.net,
            net_server: &mut *$hooks.net_server,
            net_client: Some(&mut *$hooks.net_client),
            planets: &mut $hooks.planets.all,
            presets: &$hooks.presets.all,
            universe: &mut *$hooks.universe,
            registry: $registry,
            settings: &mut *$hooks.settings,
            service: $hooks.service.as_deref_mut(),
            achievement: AchievementContext {
                console_shown: $hooks.achievement.console_shown,
                username: $hooks.achievement.username,
            },
            regions,
            blocks: Some(&mut *$hooks.blocks),
            fog_renderer: Some(&mut *$hooks.fog_renderer),
            minimap,
            player_units: &mut *$hooks.player_units,
            local_player_id: Some($hooks.local_player_id),
            command_selection: Some($hooks.command_selection.clone()),
            headless: false,
            effect_viewport: $hooks.effect_viewport,
        }
    }};
}

pub use mindustry::core::control_landing::LandingBuildings;

/// Synchronous listeners receive the same live arguments that the source Arc Events.fire exposes.
#[derive(Default)]
pub struct CampaignEvents {
    pub reset: Vec<Box<dyn FnMut(&mut Logic) -> io::Result<()>>>,
    pub state_changed: Vec<Box<dyn FnMut(&mut Logic, StateChangeEvent) -> io::Result<()>>>,
    pub world_load: Vec<Box<dyn FnMut(&mut Logic) -> io::Result<()>>>,
    pub save_write: Vec<Box<dyn FnMut(&mut Logic) -> io::Result<()>>>,
    pub save_load: Vec<Box<dyn FnMut(&mut Logic, bool) -> io::Result<()>>>,
    pub rules_load: Vec<Box<dyn for<'a> FnMut(&mut RulesLoadEvent<'a>) -> io::Result<()>>>,
    pub data_patch_load: Vec<Box<dyn for<'a> FnMut(&mut DataPatchLoadEvent<'a>) -> io::Result<()>>>,
}

/// The same synchronous SaveWriteEvent handlers used by full saves and capture saves.
pub(super) fn save_write_in_frame(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    landing_buildings: &mut LandingBuildings,
    events: &mut CampaignEvents,
) -> io::Result<()> {
    // SaveIO fires SaveWriteEvent immediately before serializing the live
    // world. This helper is shared by SaveRuntime and sector capture saves,
    // so dispatching here keeps both write paths on the same event bus.
    logic.dispatch_save_write(services)?;
    {
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut *services,
        };
        frame.fire_event(
            &mut logic.world,
            &mut logic.units,
            &mut mindustry::game::event_type::SaveWriteEvent,
            None,
            None,
        )?;
    }
    if !logic.network_client && logic.state.is_campaign() {
        let planet = &services.planets[logic.state.rules.sector.unwrap().planet as usize];
        planet.save_stats(
            services.planets,
            services.settings,
            services.registry,
            &logic.world.blocks,
        )?;
    }
    landing_buildings.force_place_all(logic, services)?;
    for listener in &mut events.save_write {
        listener(logic)?;
    }
    Ok(())
}

/// SectorInfo preparation and the generator callback stay before metadata serialization.
pub(super) fn prepare_campaign_save(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut [Planet],
    presets: &[SectorPreset],
    settings: &mut Settings,
    planet_renderer: &mut PlanetRenderer,
) -> io::Result<()> {
    runtime_context::prepare_campaign_slices(logic, registry, planets, presets, settings)?;
    let key = logic.state.rules.sector.unwrap();
    let planet = &planets[key.planet as usize];
    if let Some(kind) = &planet.generator {
        let mut result = Ok(());
        PlanetGeneratorRuntime::before_save_write_kind(
            kind,
            &planet.sectors[key.id as usize],
            |_| {
                result = planet_renderer.reload_mesh_async(
                    planet,
                    &logic.state,
                    presets,
                    &logic.world,
                    logic.network_client,
                );
            },
        );
        result?;
    }
    Ok(())
}

/// Local saves, generated sectors and network streams all end their map read
/// here, before entity data or queued network calls can access the new world.
pub(super) fn world_loaded(
    logic: &mut Logic,
    net: &Net,
    events: &mut CampaignEvents,
    client: Option<&mut SaveClient<'_>>,
    planets: &Planets,
    minimap: Option<&mut minimap_renderer::MinimapRenderer>,
    inventory: &mut BlockInventoryFragment,
    fog_renderer: &mut FogRenderer,
    app_tasks: &NativeAppTasks,
) -> io::Result<()> {
    // Inventory cells refer to the previous map's content IDs. Detach both
    // their item listeners and the held withdrawal before borrowing new tiles.
    inventory.force_hide();
    if let Some(client) = client {
        let player = logic.players.player_mut(client.player_id);
        if Mathf::zero(player.x) && Mathf::zero(player.y) {
            if let Some(core) = player.best_core(&logic.state, &logic.world, &logic.units) {
                let core = logic.world.resolve_building_ref(&logic.units, &core, None);
                player.x = core.x;
                player.y = core.y;
                client.camera_position.set(core.x, core.y);
            }
        } else {
            client.camera_position.set(player.x, player.y);
        }
        logic.players.add(client.player_id);
        if net.active() && net.server() {
            logic.players.player_mut(client.player_id).admin = true;
        }
    }
    for listener in &mut events.world_load {
        listener(logic)?;
    }
    // NetClient may dispatch a queued setMapArea before the first render tick.
    if let Some(minimap) = minimap {
        let world = &logic.world;
        let rules = &logic.state.rules;
        minimap.world_loaded(&minimap_renderer::MinimapWorld {
            world,
            rules,
            darkness: &|x, y| super::map_darkness(world, rules, planets, x, y),
        });
    }
    fog_renderer.world_loaded();
    // PlacementFragment posts the rebuild; Control's PvP post is already in
    // the queue and the active input handler can change before this executes.
    logic.world.app_tasks.post(app_tasks.repeating(|app| {
        app.ui
            .placement
            .world_loaded(&mut app.desktop_input.handler.block_mut());
        let logic = &app.logic;
        let player = logic.players.player(app.local_player_id);
        let unlock = mindustry::ctype::RuntimeUnlockContext {
            state: &logic.state,
            network_client: logic.network_client,
            settings: &mut app.ui.settings.settings,
            unlocked_event: |key| app.unlock_events.push(key),
        };
        app.ui.placement.rebuild(&PlacementContext {
            logic,
            unlock: &unlock,
            visibility: &logic.build_visibility(),
            core: player
                .core(&logic.state, &logic.world, &logic.units)
                .and_then(|build| build.items.as_ref()),
            player_is_builder: player.is_builder(&logic.world, &logic.units),
            advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
            sun_id: Planets::SUN,
        });
        Ok(())
    }));
    Ok(())
}

/// SaveRuntime owns Logic and ContentRegistry; the remaining authoritative owners are borrowed here.
pub struct DesktopCampaignHooks<'a> {
    pub script_runtime: Option<&'a mut mindustry::modding::scripts::Scripts>,
    pub script_bundle: Option<&'a mindustry::ui::Bundle>,
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub tech_tree: &'a TechTree,
    pub settings: &'a mut Settings,
    pub universe: &'a mut Universe,
    pub saves: &'a mut Saves,
    pub planet_renderer: &'a mut PlanetRenderer,
    pub landing_buildings: &'a mut LandingBuildings,
    pub events: &'a mut CampaignEvents,
    pub net: &'a mut Net,
    pub net_server: &'a mut NetServer,
    pub net_client: &'a mut NetClient,
    pub player_units: &'a mut RuntimePlayerUnitResolver,
    pub runtime_events: &'a SimulationEventBus,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: AchievementContext<'a>,
    pub blocks: &'a mut BlockRenderer,
    pub fog_renderer: &'a mut FogRenderer,
    pub local_player_id: EntityId,
    pub command_selection: mindustry::input::CommandSelection,
    pub(super) mobile_input: Option<&'a mut super::native_mobile_input::NativeMobileInput>,
    pub(super) app_tasks: &'a NativeAppTasks,
    pub world_ui: WorldUiReset<'a>,
    pub effect_viewport: Option<mindustry::graphics::Viewport>,
}

impl CampaignRuntimeHooks for DesktopCampaignHooks<'_> {
    fn campaign_resources(&mut self) -> CampaignResources<'_> {
        CampaignResources {
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            settings: self.settings,
        }
    }
}

impl MetaWriteHooks for DesktopCampaignHooks<'_> {
    fn save_playtime(&self) -> i64 {
        self.saves.get_total_playtime()
    }

    fn prepare_campaign(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        prepare_campaign_save(
            logic,
            registry,
            &mut self.planets.all,
            &self.presets.all,
            self.settings,
            self.planet_renderer,
        )
    }
    fn flush_tech_nodes(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
    ) -> io::Result<()> {
        runtime_context::flush_tech_nodes(
            self.tech_tree,
            &mut RuntimeTechContext {
                world: &mut logic.world,
                units: &mut logic.units,
                planets: self.planets,
                weathers: &mut logic.weather.definitions,
                presets: self.presets,
                settings: self.settings,
                bundle: None,
            },
        );
        Ok(())
    }
}

impl SaveRuntimeHooks for DesktopCampaignHooks<'_> {
    fn campaign_owners(&mut self) -> (&mut Planets, &mut SectorPresets) {
        (self.planets, self.presets)
    }

    fn world_load_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        world_loaded(
            logic,
            self.net,
            self.events,
            client,
            self.planets,
            resources.map(|(_, minimap, _)| minimap),
            self.world_ui.inventory,
            self.fog_renderer,
            self.app_tasks,
        )
    }

    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: MapRuntimeResources<'_>,
        action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut services = borrow_services!(self, registry, resources);
        action(logic, &mut services)
    }

    fn reset_completed(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        event: StateChangeEvent,
    ) -> io::Result<()> {
        self.saves.state_changed(event.to);
        for listener in &mut self.events.state_changed {
            listener(logic, event)?;
        }
        self.settings.manual_save()
    }

    fn reset_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
    ) -> io::Result<()> {
        if let Some(client) = client {
            let player = logic.players.player_mut(client.player_id);
            if let Some(mobile) = &mut self.mobile_input {
                mobile.reset(client.input, player);
            } else {
                client.input.reset(player);
            }
            player
                .reset(&mut logic.world, &mut logic.units, &logic.state.rules)
                .map_err(io::Error::other)?;
        }
        self.landing_buildings.reset();
        self.world_ui.reset();
        self.saves.reset_save();
        for listener in &mut self.events.reset {
            listener(logic)?;
        }
        Ok(())
    }

    fn save_write_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        let mut services = borrow_services!(self, registry, resources);
        save_write_in_frame(logic, &mut services, self.landing_buildings, self.events)
    }
    fn save_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        is_map: bool,
        client: Option<SaveClientState>,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        let mut resources = resources;
        {
            let mut services = borrow_services!(
                self,
                registry,
                resources.as_mut().map(|(regions, minimap, text)| (*regions, &mut **minimap, *text))
            );
            logic.dispatch_save_load(&mut services, is_map)?;
        }
        runtime_context::restore_campaign(
            logic,
            registry,
            self.planets,
            self.presets,
            self.settings,
            is_map,
        )?;
        if let Some(client) = client {
            let player = logic.players.player(client.player_id).reference.clone();
            let mut services = borrow_services!(self, registry, resources);
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services: &mut services,
            };
            InputHandler::check_unit(
                client.controlled_type,
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                &mut frame,
                &player,
            )?;
        }
        for listener in &mut self.events.save_load {
            listener(logic, is_map)?;
        }
        Ok(())
    }
    fn rules_load_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        from_save: bool,
    ) -> io::Result<()> {
        let mut event = RulesLoadEvent {
            rules: &mut logic.state.rules,
            from_save,
        };
        for listener in &mut self.events.rules_load {
            listener(&mut event)?;
        }
        Ok(())
    }
    fn apply_planet_rules(
        &mut self,
        sector: SectorId,
        rules: &mut Rules,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        // PendingRules.apply runs after Logic.reset and before entities are read: state is menu.
        self.planets.all[sector.planet as usize]
            .apply_rules_with_registry(rules, false, false, registry, |_| {})
            .map_err(io::Error::other)
    }
    fn random_uuid(&mut self) -> String {
        mindustry::service::random_uuid()
    }
    fn data_patch_load_event(&mut self, assets: &mut Vec<Asset>) -> io::Result<()> {
        let mut event = DataPatchLoadEvent { assets };
        for listener in &mut self.events.data_patch_load {
            listener(&mut event)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod minimap_world_load_tests {
    use super::*;
    use mindustry::{
        graphics::minimap_renderer::MinimapRenderer,
        world::{
            Block, BlockClass, BlockStore, Definition,
            blocks::environment::{AirBlock, EnvironmentBlock},
        },
    };

    #[test]
    fn world_load_allocates_and_paints_the_minimap_before_map_area_updates() {
        let mut blocks = BlockStore::new();
        let mut air = Block::new(0, "air");
        let air_floor = AirBlock::new(&mut air);
        air.map_color = mindustry::arc::graphics::Color::WHITE;
        let air = blocks.declare(air, BlockClass::AirBlock);
        let mut world = mindustry::core::World::new(blocks, 0, 0);
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(air_floor)),
        );
        let mut logic = Logic::new(world, Vec::new(), 0);
        logic.world.resize(9, 8);
        logic.state.rules = Rules {
            border_darkness: true,
            limit_map_area: true,
            limit_x: 1,
            limit_y: 2,
            limit_width: 7,
            limit_height: 5,
            ..Rules::default()
        };
        let mut minimap = MinimapRenderer::new();
        let planets = Planets { all: Vec::new() };
        let net = Net::default();
        let mut events = CampaignEvents::default();
        let mut inventory = BlockInventoryFragment::default();
        let mut fog = FogRenderer::new();
        let tasks = NativeAppTasks::default();
        world_loaded(
            &mut logic,
            &net,
            &mut events,
            None,
            &planets,
            Some(&mut minimap),
            &mut inventory,
            &mut fog,
            &tasks,
        )
        .unwrap();

        let pixmap = minimap.get_pixmap().unwrap();
        assert_eq!([pixmap.width, pixmap.height], [9, 8]);
        assert_eq!(pixmap.get_raw(4, 5), [0, 0, 0, 255]);
        assert_eq!(pixmap.get_raw(4, 3), [255; 4]);

        // The immediate rule update must keep the first texture allocation pending.
        logic.state.rules.limit_map_area = false;
        let world = &logic.world;
        let rules = &logic.state.rules;
        minimap.update_all(&minimap_renderer::MinimapWorld {
            world,
            rules,
            darkness: &|x, y| world.get_darkness(x, y, rules),
        });
        assert_eq!(minimap.get_pixmap().unwrap().get_raw(4, 5), [255; 4]);
        let loaded = minimap.take_texture_updates();
        assert!(loaded.replace && loaded.full);

        logic.world.resize(4, 5);
        world_loaded(
            &mut logic,
            &net,
            &mut events,
            None,
            &planets,
            Some(&mut minimap),
            &mut inventory,
            &mut fog,
            &tasks,
        )
        .unwrap();
        let replacement = minimap.get_pixmap().unwrap();
        assert_eq!([replacement.width, replacement.height], [4, 5]);
        assert!(minimap.take_texture_updates().replace);
    }
}
