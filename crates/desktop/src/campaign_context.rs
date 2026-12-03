// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/maps/planet/SerpuloPlanetGenerator.java
use mindustry::{
    EntityId,
    arc::{graphics::Color, math::Mathf, settings::Settings},
    content::{
        Blocks, ContentRegistry, Planets, SectorPresets, TechTree,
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
    entities::{UnitCombatAccess, combat_world::CombatEvent},
    game::{
        Rules, Saves, StateChangeEvent, Universe,
        event_type::{DataPatchLoadEvent, RulesLoadEvent},
    },
    graphics::{
        BlockRenderer, draw::RegionSource, fog_renderer::FogRenderer, g3d::PlanetRenderer,
        minimap_renderer::MinimapRenderer,
    },
    input::input_handler::InputHandler,
    io::{
        save_runtime::{MapRuntimeResources, SaveClient, SaveClientState, SaveRuntimeHooks},
        save_runtime_meta::MetaWriteHooks,
        type_io::Object,
    },
    maps::generators::PlanetGeneratorRuntime,
    modding::data::Asset,
    net::Net,
    service::AchievementContext,
    type_::SectorId,
    ui::WorldUiReset,
    world::{blocks::payloads::BuildPayload, building_configuration::BuildingConfigurationContext},
};
use std::io;

// Expanding the field borrows here lets event handlers retain disjoint Control fields.
macro_rules! borrow_services {
    ($hooks:ident, $registry:expr, $resources:expr) => {{
        let (regions, minimap) = match $resources {
            Some((regions, minimap)) => (Some(regions), Some(minimap)),
            None => (None, None),
        };
        RuntimeServices {
            announcements: Some($hooks.world_ui.announcements.clone()),
            events: $hooks.runtime_events.clone(),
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
            headless: false,
            effect_viewport: $hooks.effect_viewport,
        }
    }};
}

/// Control's detached landing buildings. Each entry owns the original Building and its subclass state.
#[derive(Default)]
pub struct LandingBuildings {
    to_be_placed: Vec<BuildPayload>,
    to_be_placed_configs: Vec<(EntityId, Object)>,
}
impl LandingBuildings {
    pub fn reset(&mut self) {
        self.to_be_placed.clear();
        self.to_be_placed_configs.clear();
    }

    pub fn stage(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
        buildings: &[EntityId],
    ) -> io::Result<()> {
        // Control records all delayed configurations before removing the first landing building.
        for &id in logic
            .state
            .teams
            .get(logic.state.rules.default_team)
            .unwrap()
            .buildings()
            .iter()
        {
            let building = &logic.world.buildings[&id];
            if logic.world.block(building.block).delay_landing_config {
                self.to_be_placed_configs.push((
                    id,
                    logic
                        .world
                        .building_configuration(id)
                        .map_err(io::Error::other)?,
                ));
            }
        }
        let mut access = UnitCombatAccess::new(&mut logic.units);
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
        for &id in buildings {
            let payload = BuildPayload::capture(
                &mut logic.world,
                id,
                &mut logic.combat,
                &mut access,
                &mut frame,
                None,
            )?;
            self.to_be_placed.push(payload);
        }
        Ok(())
    }
    fn place_land_build(
        payload: BuildPayload,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let (position, rotation, block, x, y) = (
            payload.build.tile,
            payload.build.rotation,
            payload.build.block,
            payload.build.x,
            payload.build.y,
        );
        let mut access = UnitCombatAccess::new(&mut logic.units);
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
        payload.place(
            &mut logic.world,
            position >> 16,
            position as i16 as i32,
            rotation,
            &mut logic.combat,
            &mut access,
            &mut frame,
        )?;
        logic.combat.events.push(CombatEvent::EffectBlock {
            name: "coreBuildBlock".into(),
            x,
            y,
            rotation: 0.0,
            color: Color::WHITE,
            block,
        });
        let block = logic.world.block(block);
        logic.combat.events.push(CombatEvent::Effect {
            name: block.place_effect.clone(),
            x,
            y,
            rotation: block.size as f32,
            color: Color::WHITE,
        });
        Ok(())
    }
    pub fn place_pending(
        &mut self,
        id: EntityId,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        if let Some(index) = self
            .to_be_placed
            .iter()
            .position(|payload| payload.build.id == id)
        {
            Self::place_land_build(self.to_be_placed.swap_remove(index), logic, services)?;
        }
        Ok(())
    }
    pub fn configure_placed(&mut self, logic: &mut Logic) -> io::Result<()> {
        let visibility = crate::visibility(logic);
        let advanced_launch_pad_unlocked = logic.world.blocks[Blocks::ADVANCED_LAUNCH_PAD as usize]
            .unlocked_rules(logic.network_client, &logic.state.rules.researched);
        for (id, config) in &self.to_be_placed_configs {
            logic
                .world
                .configure_any(
                    *id,
                    config,
                    &BuildingConfigurationContext {
                        rules: &logic.state.rules,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked,
                        planet: logic.state.rules.sector.map(|sector| sector.planet),
                        sun_id: Planets::SUN,
                        unit_types: &logic.units.unit_types,
                    },
                )
                .map_err(io::Error::other)?;
        }
        self.to_be_placed_configs.clear();
        Ok(())
    }
    pub fn force_place_all(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        for payload in std::mem::take(&mut self.to_be_placed) {
            Self::place_land_build(payload, logic, services)?;
        }
        self.configure_placed(logic)
    }
}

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

/// Control's WorldLoadEvent listeners shared by local saves and NetworkIO.
pub fn world_loaded(
    logic: &mut Logic,
    net: &Net,
    events: &mut CampaignEvents,
    client: Option<&mut SaveClient<'_>>,
) -> io::Result<()> {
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
    Ok(())
}

/// SaveRuntime owns Logic and ContentRegistry; the remaining authoritative owners are borrowed here.
pub struct DesktopCampaignHooks<'a> {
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
        runtime_context::prepare_campaign(
            logic,
            registry,
            self.planets,
            self.presets,
            self.settings,
        )?;
        let key = logic.state.rules.sector.unwrap();
        let planet = &self.planets.all[key.planet as usize];
        if let Some(kind) = &planet.generator {
            let mut result = Ok(());
            PlanetGeneratorRuntime::before_save_write_kind(
                kind,
                &planet.sectors[key.id as usize],
                |_| {
                    result = self.planet_renderer.reload_mesh_async(
                        planet,
                        &logic.state,
                        &self.presets.all,
                        &logic.world,
                        logic.network_client,
                    );
                },
            );
            result?;
        }
        Ok(())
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
    fn world_load_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
        _resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        world_loaded(logic, self.net, self.events, client)
    }

    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: Option<(&dyn RegionSource, &mut MinimapRenderer)>,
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
            client.input.reset(player);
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
        if !logic.network_client && logic.state.is_campaign() {
            let planet = &self.planets.all[logic.state.rules.sector.unwrap().planet as usize];
            planet.save_stats(&self.planets.all, self.settings, registry)?;
        }
        let mut services = borrow_services!(self, registry, resources);
        self.landing_buildings
            .force_place_all(logic, &mut services)?;
        for listener in &mut self.events.save_write {
            listener(logic)?;
        }
        Ok(())
    }
    fn save_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        is_map: bool,
        client: Option<SaveClientState>,
        resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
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
    fn apply_planet_rules(&mut self, sector: SectorId, rules: &mut Rules) -> io::Result<()> {
        // PendingRules.apply runs after Logic.reset and before entities are read: state is menu.
        self.planets.all[sector.planet as usize].apply_rules(rules, false, false, |_| {});
        Ok(())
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
