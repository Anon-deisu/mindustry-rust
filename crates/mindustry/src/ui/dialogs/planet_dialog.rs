// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java
mod icons;
mod planet_list;
mod projections;
mod sector_list;
mod selection;
mod stats;

use super::{
    campaign_rules_dialog::CampaignRulesDialog, launch_loadout_dialog::LaunchLoadoutDialog,
    research_dialog::CampaignView, sector_select_dialog::SectorSelectDialog,
};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::Vec3,
        scene::ui::{scroll_pane::ScrollPane, text_field::TextField, tooltip::TooltipTarget},
        settings::Settings,
    },
    content::Planets,
    ctype::{ContentRef, ContentType, ContentValue},
    game::{Saves, Schematic},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
        g3d::{Camera3D, PlanetParams, PlanetScene, planet_renderer::OUTLINE_RAD},
    },
    input::{Gesture, TouchPhase},
    maps::generators::{
        planet_generator::PlanetGenerator, world_generator::PlanetGeneratorRuntime,
    },
    type_::{Planet, Sector, SectorId},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{ContentIcons, icon_code, icon_font},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlanetMode {
    #[default]
    Look,
    Select,
    PlanetLaunch,
}
#[derive(Clone, Debug, PartialEq)]
pub enum PlanetCommand {
    Closed,
    Research,
    CampaignRules(ContentId),
    SaveCampaignRules(ContentId),
    RememberPlanet(ContentId),
    CampaignChosen(ContentId),
    /// Saving updates the best available core before looking for a launcher.
    PlaySector(SectorId),
    SectorSelected(SectorId),
    ViewSubmission(String),
    RenameSector {
        sector: SectorId,
        name: String,
    },
    SetSectorIcon {
        sector: SectorId,
        icon: Option<String>,
        content: Option<ContentValue>,
    },
    AbandonSector(SectorId),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Research,
    Planet(ContentId),
    Rules,
    Expand,
    Search,
    Sector(SectorId),
    Play,
    Submission,
    Stats,
    Rename,
    Icon,
    Choice(ContentId),
    Choose,
    Abandon,
    IconEntry(usize),
}
#[derive(Default)]
pub(super) struct CampaignPinch {
    gestures: crate::editor::editor_gestures::EditorGestures,
    start_zoom: f32,
}

impl CampaignPinch {
    pub(super) fn active(&self) -> bool {
        self.gestures.pinching()
    }

    pub(super) fn update(
        &mut self,
        id: u64,
        phase: TouchPhase,
        point: [f32; 2],
        time_ns: u64,
        accepts: bool,
        zoom: f32,
    ) -> Option<(f32, f32, f32)> {
        let gestures = self.gestures.handle(id, phase, point, time_ns, accepts);
        if phase == TouchPhase::Down && self.active() {
            self.start_zoom = zoom;
        }
        gestures.into_iter().find_map(|gesture| match gesture {
            Gesture::Zoom {
                initial_distance,
                distance,
            } => Some((self.start_zoom, initial_distance, distance)),
            _ => None,
        })
    }
}

pub struct PlanetDialog {
    pub shown: bool,
    pub state: PlanetParams,
    pub zoom: f32,
    pub selected: Option<SectorId>,
    pub hovered: Option<SectorId>,
    pub launch_sector: Option<SectorId>,
    pub launch_candidates: Vec<ContentId>,
    pub mode: PlanetMode,
    pub launching: bool,
    pub sectors_shown: bool,
    pub mobile: bool,
    pub debug_select: bool,
    pub debug_sector_attack_edit: bool,
    pub show_sector_submissions: bool,
    selection: selection::SelectionPanel,
    planet_list: planet_list::PlanetList,
    sector_rows: Vec<(SectorId, Bounds)>,
    pub search_text: String,
    pub new_presets: Vec<SectorId>,
    pub campaign_rules: CampaignRulesDialog,
    pub select_dialog: SectorSelectDialog,
    pub loadouts: LaunchLoadoutDialog,
    pub campaign_choice: bool,
    pub had_serpulo_remaps: bool,
    pub stats_sector: Option<SectorId>,
    choice: Option<ContentId>,
    icon_grid: Option<icons::IconGrid>,
    icon_tooltip: Option<TooltipTarget>,
    search: TextField,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    dragging: bool,
    pinch: CampaignPinch,
    moved: bool,
    list_pane: Bounds,
    list_scroll: ScrollPane,
    stats_scroll: ScrollPane,
    seconds: f32,
    preset_show: f32,
    preset_announced: bool,
    interaction_time: f32,
    last_click: Option<(SectorId, f32)>,
    last_sector: Option<SectorId>,
    camera: Option<Camera3D>,
    panel_alpha: f32,
    required_loadouts: std::collections::HashMap<SectorId, crate::type_::ItemSeq>,
}
impl Default for PlanetDialog {
    fn default() -> Self {
        Self {
            shown: false,
            state: PlanetParams {
                draw_ui: true,
                ..Default::default()
            },
            zoom: 1.0,
            selected: None,
            hovered: None,
            launch_sector: None,
            launch_candidates: Vec::new(),
            mode: PlanetMode::Look,
            launching: false,
            sectors_shown: false,
            mobile: false,
            debug_select: false,
            debug_sector_attack_edit: false,
            show_sector_submissions: false,
            selection: Default::default(),
            planet_list: Default::default(),
            sector_rows: Vec::new(),
            search_text: String::new(),
            new_presets: Vec::new(),
            campaign_rules: Default::default(),
            select_dialog: Default::default(),
            loadouts: Default::default(),
            campaign_choice: false,
            had_serpulo_remaps: false,
            stats_sector: None,
            choice: None,
            icon_grid: None,
            icon_tooltip: None,
            search: TextField::default(),
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            dragging: false,
            pinch: Default::default(),
            moved: false,
            list_pane: Bounds::default(),
            list_scroll: ScrollPane::default(),
            stats_scroll: ScrollPane::default(),
            seconds: 0.0,
            preset_show: 0.0,
            preset_announced: false,
            interaction_time: 0.0,
            last_click: None,
            last_sector: None,
            camera: None,
            panel_alpha: 1.0,
            required_loadouts: std::collections::HashMap::new(),
        }
    }
}
impl PlanetDialog {
    /// ResearchDialog.hidden rebuilds the planet UI without changing the selected sector.
    pub fn setup(&mut self) {
        self.search_text.clear();
        self.search = TextField::default();
        self.pinch = Default::default();
        self.sector_rows.clear();
        self.planet_list = Default::default();
        self.selection = Default::default();
        self.icon_tooltip = None;
        self.zoom = 1.0;
        self.state.zoom = 1.0;
        self.state.ui_alpha = 1.0;
        self.list_scroll = ScrollPane::default();
        self.list_pane = Bounds::default();
    }
    pub fn projection_icon_names() -> &'static [&'static str] {
        static NAMES: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
        NAMES.get_or_init(|| {
            let mut names = super::schematic_tags::ACCESSIBLE_ICONS.to_vec();
            names.extend(["lock", "none"]);
            names
        })
    }
    pub fn touch(
        &mut self,
        id: u64,
        phase: TouchPhase,
        point: [f32; 2],
        time_ns: u64,
        accepts: bool,
        planet: &Planet,
    ) {
        if let Some((zoom, initial, distance)) = self
            .pinch
            .update(id, phase, point, time_ns, accepts, self.zoom)
        {
            self.zoom = (initial / distance * zoom).clamp(planet.min_zoom, planet.max_zoom);
        }
        if self.pinch.active() || phase == TouchPhase::Cancel {
            self.moved = true;
        }
    }
    pub fn popup_shown(&self) -> bool {
        self.campaign_choice
            || self.stats_sector.is_some()
            || self.icon_grid.is_some()
            || self.select_dialog.shown
    }
    pub fn icon_tooltip_target(&self) -> Option<TooltipTarget> {
        if self.shown && !self.popup_shown() && self.selected.is_some() {
            self.icon_tooltip.clone()
        } else {
            None
        }
    }
    pub fn required_launch_resources(&self, sector: SectorId) -> Option<&crate::type_::ItemSeq> {
        self.required_loadouts.get(&sector)
    }
    pub fn prepare_loadouts(
        &mut self,
        view: &CampaignView<'_>,
        registry: &crate::content::ContentRegistry,
        waves: &mut crate::game::Waves,
    ) -> Result<(), String> {
        self.required_loadouts.clear();
        for planet in &view.planets.all {
            for sector in &planet.sectors {
                let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
                if let Some(required) = PlanetGeneratorRuntime::required_loadout(
                    planet,
                    sector,
                    preset,
                    &view.logic.world,
                    registry,
                    waves,
                    Planets::SUN,
                )? {
                    self.required_loadouts.insert(sector.key, required);
                }
            }
        }
        Ok(())
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
        self.campaign_rules.resize(width, height, scale);
        self.select_dialog.resize(width, height, scale);
        self.loadouts.resize(width, height, scale);
        if let Some(grid) = &mut self.icon_grid {
            grid.resize(self.viewport, scale);
        }
    }
    pub fn pointer(&self) -> [f32; 2] {
        self.pointer
    }
    pub fn set_hovered(&mut self, sector: Option<SectorId>) {
        self.hovered = sector;
    }
    pub fn set_camera(&mut self, camera: &Camera3D) {
        self.camera = Some(camera.clone());
    }
    fn hovered_planet(&self, view: &CampaignView<'_>) -> Option<ContentId> {
        let ray = self
            .camera
            .as_ref()?
            .mouse_ray(self.pointer[0], self.pointer[1]);
        view.planets
            .all
            .iter()
            .filter(|planet| self.selectable_planet(planet, view))
            .filter_map(|planet| {
                let point = ray.intersect_sphere(planet.position, OUTLINE_RAD * planet.radius)?;
                Some((planet.id, point.dst2(ray.origin)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }
    /// Newly announced sectors are returned for the owner to persist `info.shown` immediately.
    pub fn show(
        &mut self,
        view: &CampaignView<'_>,
        settings: &Settings,
        seconds: f32,
    ) -> Result<Vec<SectorId>, &'static str> {
        if view.logic.network_client {
            return Err("@map.multiplayer");
        }
        self.seconds = seconds;
        self.mode = PlanetMode::Look;
        self.state.planet = view
            .logic
            .state
            .rules
            .sector
            .map(|sector| sector.planet)
            .unwrap_or_else(|| {
                view.planets
                    .all
                    .iter()
                    .find(|planet| planet.name == settings.get_string_or("lastplanet", "serpulo"))
                    .map_or(Planets::SERPULO, |planet| planet.id)
            });
        if !self.selectable_planet(&view.planets.all[self.state.planet as usize], view) {
            self.state.planet = Planets::SERPULO;
        }
        self.selected = None;
        self.hovered = None;
        self.launch_sector = if view.logic.state.game_over {
            None
        } else {
            view.logic.state.rules.sector
        };
        self.launching = false;
        self.state.other_cam_pos = None;
        self.panel_alpha = 1.0;
        self.camera = None;
        self.last_click = None;
        self.setup();
        self.stats_sector = None;
        self.icon_grid = None;
        self.preset_show = 0.0;
        self.preset_announced = false;
        self.new_presets.clear();
        let announced: Vec<_> = view
            .presets
            .all
            .iter()
            .filter(|preset| {
                preset.planet == Some(self.state.planet)
                    && preset.require_unlock
                    && !preset.always_unlocked
                    && view.unlocked_local(&preset.content_value())
            })
            .filter_map(|preset| {
                let key = preset.sector?;
                let sector = view.sector(key);
                (sector.preset == Some(preset.id)
                    && !sector.info.shown
                    && !sector.has_base(&view.logic.state))
                .then_some(key)
            })
            .collect();
        self.new_presets.extend(announced.iter().copied());
        let last = view.planets.all[self.state.planet as usize].get_last_sector(settings);
        self.last_sector = last.map(|sector| sector.key);
        if let Some(last) = last {
            if !self.new_presets.is_empty() {
                self.new_presets.push(last.key);
            }
            self.look_at(last, view);
        }
        self.new_presets.reverse();
        self.shown = true;
        self.campaign_choice = !settings.get_bool_or("campaignselect", false)
            && !view.planets.all.iter().any(|planet| {
                planet
                    .sectors
                    .iter()
                    .any(|sector| sector.has_base(&view.logic.state))
            });
        self.choice = None;
        if self.campaign_choice {
            self.state.planet = Planets::SUN;
        }
        Ok(announced)
    }
    pub fn show_select(&mut self, launch: SectorId, seconds: f32, view: &CampaignView<'_>) {
        self.seconds = seconds;
        self.shown = true;
        self.mode = PlanetMode::Select;
        self.state.planet = launch.planet;
        self.launch_sector = Some(launch);
        self.selected = None;
        self.hovered = None;
        self.campaign_choice = false;
        self.new_presets.clear();
        self.look_at(view.sector(launch), view);
        self.camera = None;
        self.last_click = None;
        self.panel_alpha = 1.0;
        self.setup();
        self.state.other_cam_pos = None;
        self.launching = false;
    }
    pub fn show_planet_launch(
        &mut self,
        from: SectorId,
        candidates: Vec<ContentId>,
        view: &CampaignView<'_>,
        settings: &mut Settings,
    ) -> Vec<crate::game::event_type::UnlockEvent> {
        self.shown = true;
        self.mode = PlanetMode::PlanetLaunch;
        self.launch_sector = Some(from);
        self.launch_candidates = candidates;
        self.selected = None;
        self.hovered = None;
        self.campaign_choice = false;
        self.new_presets.clear();
        self.launching = false;
        self.camera = None;
        self.last_click = None;
        self.panel_alpha = 0.0;
        self.setup();
        let mut unlocks = Vec::new();
        if self.launch_candidates.len() == 1 {
            self.state.planet = self.launch_candidates[0];
            self.state.other_cam_pos = Some(view.planets.all[from.planet as usize].position);
            self.state.other_cam_alpha = 0.0;
            let destination = view.planets.all[self.state.planet as usize]
                .get_start_sector()
                .unwrap();
            if let Some(id) = destination.preset {
                view.presets.all[id as usize].unlock(&mut crate::ctype::RuntimeUnlockContext {
                    state: &view.logic.state,
                    network_client: view.logic.network_client,
                    settings,
                    unlocked_event: |content| {
                        unlocks.push(crate::game::event_type::UnlockEvent { content })
                    },
                });
            }
            self.selected = Some(destination.key);
        }
        self.last_sector = view.planets.all[self.state.planet as usize]
            .get_last_sector(settings)
            .map(|sector| sector.key);
        unlocks
    }
    pub fn play_completed(&mut self) {
        self.shown = false;
        self.launching = false;
    }
    pub fn selectable_planet(&self, planet: &Planet, view: &CampaignView<'_>) -> bool {
        if planet.removed {
            return false;
        }
        match self.mode {
            PlanetMode::Select => planet.id == self.state.planet,
            PlanetMode::PlanetLaunch => self.launch_sector.is_some_and(|sector| {
                self.launch_candidates.contains(&planet.id)
                    || (sector.planet == planet.id && planet.allow_self_sector_launch)
            }),
            PlanetMode::Look => {
                (planet.always_unlocked && planet.is_landable())
                    || planet
                        .sectors
                        .iter()
                        .any(|sector| sector.has_base(&view.logic.state))
                    || self.debug_select
            }
        }
    }
    pub fn can_select(&self, sector: &Sector, view: &CampaignView<'_>) -> bool {
        let planet = &view.planets.all[sector.planet as usize];
        let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
        let state = &view.logic.state;
        if self.mode == PlanetMode::Select {
            return sector.has_base(state)
                && self
                    .launch_sector
                    .is_some_and(|from| from.planet == sector.planet);
        }
        if self.mode == PlanetMode::PlanetLaunch
            && (sector.has_base(state) || preset.is_some_and(|preset| preset.add_starting_items))
        {
            return false;
        }
        if planet.generator.is_none()
            || sector.is_shielded(state, view.logic.network_client, preset, |key| {
                view.sector(key)
                    .is_captured(state, view.logic.network_client)
            })
        {
            return false;
        }
        if sector.has_base(state) || sector.id == planet.start_sector {
            return true;
        }
        if let Some(preset) = preset.filter(|preset| preset.require_unlock) {
            return view.unlocked_local(&preset.content_value())
                || preset.tech_node.is_none_or(|id| {
                    view.tree.get(id).parent.is_none_or(|parent| {
                        let content = &view.tree.get(parent).content;
                        let key = content.key();
                        view.unlocked_local(content)
                            && (key.content_type != ContentType::Sector
                                || view
                                    .sector(view.presets.all[key.id as usize].sector.unwrap())
                                    .has_base(state))
                    })
                });
        }
        if self.mode == PlanetMode::PlanetLaunch {
            PlanetGenerator::allow_accelerator_landing(planet)
        } else {
            PlanetGeneratorRuntime::allow_landing_kind(
                planet.generator.as_ref().unwrap(),
                planet,
                sector,
                state,
                view.logic.network_client,
                &view.logic.world,
                &view.logic.units,
            )
        }
    }
    pub fn find_launcher(&self, sector: &Sector, view: &CampaignView<'_>) -> Option<SectorId> {
        let planet = &view.planets.all[sector.planet as usize];
        if self.mode == PlanetMode::PlanetLaunch || planet.generator.is_none() {
            return self.launch_sector;
        }
        let actual = self
            .launch_sector
            .filter(|from| from.planet == sector.planet);
        PlanetGeneratorRuntime::find_launch_candidate_kind(
            planet.generator.as_ref().unwrap(),
            planet,
            sector,
            actual,
            &view.logic.state,
            view.logic.network_client,
            &view.logic.world,
            sector.preset.map(|id| &view.presets.all[id as usize]),
            self.required_loadouts.get(&sector.key),
            |sector| view.sector_items(sector),
            &view.logic.units,
        )
        .or_else(|| {
            actual.filter(|from| {
                !view
                    .sector(*from)
                    .is_attacked(&view.logic.state, view.logic.network_client)
            })
        })
    }
    pub fn is_locked(&self, sector: &Sector, view: &CampaignView<'_>) -> bool {
        sector.preset.is_some_and(|id| {
            let preset = &view.presets.all[id as usize];
            !view.unlocked_local(&preset.content_value())
                && !sector.has_base(&view.logic.state)
                && preset.tech_node.is_some()
        })
    }
    pub fn has_no_candidate(&self, sector: &Sector, view: &CampaignView<'_>) -> bool {
        sector.id != view.planets.all[sector.planet as usize].start_sector
            && !sector.has_base(&view.logic.state)
            && self.find_launcher(sector, view).is_none()
    }
    pub fn can_play(&self, sector: &Sector, view: &CampaignView<'_>) -> bool {
        !self.is_locked(sector, view) && !self.has_no_candidate(sector, view)
    }
    fn name(&self, key: SectorId, view: &CampaignView<'_>) -> String {
        let sector = view.sector(key);
        sector.name(
            &view.planets.all[key.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        )
    }
    fn name_with_icon(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
        icons: &ContentIcons,
    ) -> String {
        let name = self.name(sector.key, view);
        if let Some(glyph) =
            sector.icon_char(|key| icons.unicode_str(&view.content(key).name).to_owned())
        {
            format!("{glyph} {name}")
        } else {
            name
        }
    }
    pub fn look_at(&mut self, sector: &Sector, view: &CampaignView<'_>) {
        if sector.tile.corners.is_empty() {
            return;
        }
        self.state.planet = sector.planet;
        let planet = &view.planets.all[sector.planet as usize];
        self.state.cam_pos = sector.tile.v;
        self.state
            .cam_pos
            .rotate(Vec3::Y, -planet.rotation(self.seconds));
        self.zoom = self.zoom.clamp(planet.min_zoom, planet.max_zoom);
    }
    fn pan_to(&mut self, sector: &Sector, alpha: f32, view: &CampaignView<'_>) {
        let planet = &view.planets.all[sector.planet as usize];
        let mut direction = sector.tile.v;
        direction
            .rotate(Vec3::Y, -planet.rotation(self.seconds))
            .set_length(self.state.cam_pos.len());
        self.state.cam_pos.slerp(direction, alpha);
    }
    fn view_planet(&mut self, planet: ContentId, view: &CampaignView<'_>) {
        self.state.planet = planet;
        self.selected = None;
        self.hovered = None;
        self.new_presets.clear();
        let p = &view.planets.all[planet as usize];
        self.zoom = self.zoom.clamp(p.min_zoom, p.max_zoom);
        self.last_click = None;
        self.list_scroll = ScrollPane::default();
        self.list_pane = Bounds::default();
    }
    pub fn update(
        &mut self,
        delta_seconds: f32,
        seconds: f32,
        view: &CampaignView<'_>,
    ) -> Option<String> {
        self.seconds = seconds;
        if !self.shown {
            return None;
        }
        self.planet_list.scroll.act(delta_seconds);
        self.list_scroll.act(delta_seconds);
        self.campaign_rules.act(delta_seconds);
        self.select_dialog.act(delta_seconds);
        self.loadouts.act(delta_seconds);
        if self.stats_sector.is_some() {
            self.stats_scroll.act(delta_seconds);
        }
        if let Some(grid) = &mut self.icon_grid {
            grid.scroll.act(delta_seconds);
        }
        let delta = delta_seconds * 60.0;
        self.interaction_time += delta_seconds;
        if let Some(other) = self.state.other_cam_pos {
            self.state.other_cam_alpha +=
                (1.0 - self.state.other_cam_alpha) * (1.0 - 0.95_f32.powf(delta));
            self.state.cam_pos = Vec3::new(0.0, 4.0, 0.1);
            if (self.state.other_cam_alpha - 1.0).abs() <= 0.01 {
                let planet = &view.planets.all[self.state.planet as usize];
                let mut position = other;
                position
                    .slerp(planet.position, self.state.other_cam_alpha)
                    .add(self.state.cam_pos)
                    .sub(planet.position);
                self.state.cam_pos = position;
                self.state.other_cam_pos = None;
                if let Some(start) = planet.get_start_sector() {
                    self.new_presets.push(start.key);
                }
            }
        }
        if self.state.other_cam_pos.is_none() {
            self.panel_alpha += (1.0 - self.panel_alpha) * (1.0 - 0.9_f32.powf(delta));
        }
        if self.launching {
            if let Some(key) = self.selected {
                self.pan_to(view.sector(key), 0.1, view);
            }
        }
        let mut announcement = None;
        if let Some(key) = self.new_presets.last().copied() {
            self.preset_show += delta;
            self.pan_to(view.sector(key), 0.11, view);
            self.zoom = 0.75;
            if self.preset_show >= 20.0 && !self.preset_announced && self.new_presets.len() > 1 {
                self.preset_announced = true;
                announcement = Some(format!(
                    "{} [accent]{}",
                    icon_code("lockOpen").unwrap(),
                    self.name(key, view)
                ));
            }
            if self.preset_show > 144.0 {
                self.new_presets.pop();
                self.preset_show = 0.0;
                self.preset_announced = false;
            }
        }
        let planet = &view.planets.all[self.state.planet as usize];
        if !planet.has_grid() {
            self.hovered = planet.is_landable().then(|| planet.sectors[0].key);
            self.selected = self.hovered;
        }
        self.state.zoom += (self.zoom - self.state.zoom) * (1.0 - 0.6_f32.powf(delta));
        self.state.ui_alpha += (if self.state.zoom < 1.9 { 1.0 } else { 0.0 }
            - self.state.ui_alpha)
            * (1.0 - 0.9_f32.powf(delta));
        announcement
    }
    pub fn draw_hover(
        &self,
        list: &mut DrawList,
        scene: &PlanetScene,
        view: &CampaignView<'_>,
        content_icons: &crate::ui::fonts::ContentIcons,
    ) {
        if let Some(key) = self.hovered {
            let planet = &view.planets.all[key.planet as usize];
            if !planet.has_grid() {
                return;
            }
            let sector = view.sector(key);
            let p = scene.project_sector(planet, sector);
            let text = if self.can_select(sector, view) {
                format!("[accent][[ [white]{} [accent] ]", self.name(key, view))
            } else {
                let mut text = String::new();
                if !(sector.preset.is_none() && !planet.allow_launch_to_numbered) {
                    if self.mode == PlanetMode::PlanetLaunch {
                        text.push_str("[gray]");
                        text.push(icon_code("cancel").unwrap());
                    } else if self.mode != PlanetMode::Select {
                        if let Some(kind) = &planet.generator {
                            PlanetGeneratorRuntime::get_locked_text_kind(
                                kind,
                                planet,
                                sector,
                                &view.logic.state,
                                view.logic.network_client,
                                sector.preset.map(|id| &view.presets.all[id as usize]),
                                |key| {
                                    view.sector(key)
                                        .is_captured(&view.logic.state, view.logic.network_client)
                                },
                                content_icons,
                                &mut text,
                                |key| view.bundle.resolve(&format!("@{key}")).to_owned(),
                            );
                        }
                    }
                }
                text
            };
            list.color = Color {
                a: self.state.ui_alpha,
                ..WHITE
            };
            list.text(
                text,
                [p[0], p[1]],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
    }
    fn footer(&self, right: bool) -> Bounds {
        Bounds::new(
            if right {
                self.viewport[0] - 202.0 * self.scale
            } else {
                2.0 * self.scale
            },
            2.0 * self.scale,
            200.0 * self.scale,
            54.0 * self.scale,
        )
    }
    fn list_button(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] - 290.0 * self.scale,
            self.viewport[1] - 60.0 * self.scale,
            290.0 * self.scale,
            60.0 * self.scale,
        )
    }
    fn sectors<'a>(&self, view: &'a CampaignView<'_>, saves: &Saves) -> Vec<&'a Sector> {
        let mut all: Vec<_> = view.planets.all[self.state.planet as usize]
            .sectors
            .iter()
            .filter(|sector| {
                sector.has_base(&view.logic.state)
                    && self
                        .name(sector.key, view)
                        .to_lowercase()
                        .contains(&self.search_text.to_lowercase())
            })
            .collect();
        all.sort_by_key(|sector| {
            (
                !sector.is_attacked(&view.logic.state, view.logic.network_client),
                sector.save.map_or(0, |id| {
                    (saves.slot(id).meta.as_ref().unwrap().time_played as i32).wrapping_neg()
                }),
            )
        });
        all
    }
    fn popup_button(&self, right: bool) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0
                + if right {
                    5.0 * self.scale
                } else {
                    -215.0 * self.scale
                },
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn choice_bounds(&self, index: usize) -> Bounds {
        let size = if self.mobile { 220.0 } else { 320.0 } * self.scale;
        Bounds::new(
            self.viewport[0] / 2.0 - size + index as f32 * size,
            (self.viewport[1] - size) / 2.0 + 50.0 * self.scale,
            size,
            size,
        )
    }
    fn choice_confirm(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * self.scale,
            8.0 * self.scale,
            300.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self, view: &CampaignView<'_>) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.campaign_choice {
            for (i, id) in [Planets::SERPULO, Planets::EREKIR].into_iter().enumerate() {
                if self.choice_bounds(i).contains(x, y) {
                    return Some(Hit::Choice(id));
                }
            }
            return (self.choice.is_some() && self.choice_confirm().contains(x, y))
                .then_some(Hit::Choose);
        }
        if let Some(grid) = &self.icon_grid {
            if self.icon_back().contains(x, y) {
                return Some(Hit::Back);
            }
            return grid.hit(x, y);
        }
        if let Some(key) = self.stats_sector {
            let has_base = view.sector(key).has_base(&view.logic.state);
            return if self.stats_back(has_base).contains(x, y) {
                Some(Hit::Back)
            } else if has_base && self.popup_button(true).contains(x, y) {
                Some(Hit::Abandon)
            } else {
                None
            };
        }
        if self.footer(false).contains(x, y) {
            return Some(Hit::Back);
        }
        if self.mode == PlanetMode::Look && self.footer(true).contains(x, y) {
            return Some(Hit::Research);
        }
        if self.mode != PlanetMode::Select
            && let Some(hit) = self.planet_list.hit(self.pointer)
        {
            return Some(hit);
        }
        if self.has_sector_list(view) {
            if self.list_button().contains(x, y) {
                return Some(Hit::Expand);
            }
            if self.sectors_shown && self.list_pane.contains(x, y) {
                if !self.list_scroll.area.contains(x, y) {
                    return None;
                }
                if self.search.bounds.contains(x, y) {
                    return Some(Hit::Search);
                }
                return self
                    .sector_rows
                    .iter()
                    .find(|(_, bounds)| bounds.contains(x, y))
                    .map(|(sector, _)| Hit::Sector(*sector));
            }
        }
        self.selection.hit(self.selected, self.pointer)
    }
    fn scroll_target(&mut self, view: &CampaignView<'_>) -> Option<&mut ScrollPane> {
        if self.campaign_choice {
            return None;
        }
        if self.icon_grid.is_some() {
            return self.icon_grid.as_mut().map(|grid| &mut grid.scroll);
        }
        if self.stats_sector.is_some() {
            return Some(&mut self.stats_scroll);
        }
        if self.mode != PlanetMode::Select && self.planet_list.contains(self.pointer) {
            return Some(&mut self.planet_list.scroll);
        }
        if self.sectors_shown
            && self.has_sector_list(view)
            && self.list_pane.contains(self.pointer[0], self.pointer[1])
        {
            return Some(&mut self.list_scroll);
        }
        None
    }
    pub fn over_scroll_pane(&self) -> bool {
        (self.mode != PlanetMode::Select && self.planet_list.contains(self.pointer))
            || (self.sectors_shown && self.list_pane.contains(self.pointer[0], self.pointer[1]))
    }
    pub(crate) fn editor_target(&self, view: &CampaignView<'_>) -> Option<SectorId> {
        if self.debug_sector_attack_edit && self.on_main_view(view) && self.hit(view).is_none() {
            self.hovered
        } else {
            None
        }
    }
    fn on_main_view(&self, view: &CampaignView<'_>) -> bool {
        let [x, y] = self.pointer;
        !self.popup_shown()
            && !(self.mode != PlanetMode::Select && self.planet_list.contains(self.pointer))
            && !self.selection.contains(self.selected, self.pointer)
            && !(self.sectors_shown && self.has_sector_list(view) && self.list_pane.contains(x, y))
    }
    /// The first two Back actions stay in the map; only the final one posts hide().
    pub fn back_closes(&mut self) -> bool {
        if self.new_presets.len() > 1 {
            self.new_presets.truncate(1);
            false
        } else {
            self.selected.take().is_none()
        }
    }
    fn play_selected(&mut self, view: &CampaignView<'_>) -> Option<PlanetCommand> {
        let key = self.selected?;
        let sector = view.sector(key);
        if !self.can_play(sector, view) {
            return None;
        }
        if sector.is_being_played(&view.logic.state, view.logic.network_client) {
            self.shown = false;
            return Some(PlanetCommand::Closed);
        }
        if self.mode != PlanetMode::Look {
            return Some(PlanetCommand::SectorSelected(key));
        }
        Some(PlanetCommand::PlaySector(key))
    }
    pub fn launch_setup(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
    ) -> Option<(SectorId, ContentRef)> {
        let from = self.find_launcher(sector, view)?;
        let best_core = &view.sector(from).info.best_core_type;
        let core = if sector.allow_launch_schematics(
            &view.planets.all[sector.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        ) && Schematic::is_core(view.logic.world.resolve_block(best_core))
        {
            best_core.clone()
        } else {
            view.planets.all[from.planet as usize].default_core.clone()
        };
        Some((from, core))
    }
    pub fn input(
        &mut self,
        event: UiInput,
        view: &CampaignView<'_>,
        menus: &mut crate::ui::menus::Menus,
    ) -> Option<PlanetCommand> {
        match event {
            UiInput::PointerMoved { x, y } => {
                let dx = x - self.pointer[0];
                let dy = y - self.pointer[1];
                self.pointer = [x, y];
                self.moved |= self.planet_list.scroll.drag(self.pointer);
                self.moved |= self.list_scroll.drag(self.pointer);
                self.moved |= self.stats_scroll.drag(self.pointer);
                if let Some(grid) = &mut self.icon_grid {
                    self.moved |= grid.scroll.drag(self.pointer);
                }
                if self.dragging && !self.pinch.active() {
                    self.new_presets.clear();
                    let up = self.state.cam_pos.angle(Vec3::Y);
                    let speed = 1.0 - (up - 90.0).abs() / 90.0;
                    self.state
                        .cam_pos
                        .rotate(self.state.cam_up, dx / 9.0 * speed);
                    let amount = (up + dy / 10.0).clamp(1.0, 179.0) - up;
                    let mut axis = self.state.cam_up;
                    axis.rotate(self.state.cam_dir, 90.0);
                    self.state.cam_pos.rotate(axis, amount);
                    self.moved |= dx.abs() + dy.abs() > 2.0;
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(view);
                let point = self.pointer;
                let flick = self.pressed != Some(Hit::Search);
                self.moved = self
                    .scroll_target(view)
                    .is_some_and(|pane| pane.press(point, flick));
                self.dragging = self.pressed.is_none()
                    && self.on_main_view(view)
                    && (self.new_presets.is_empty()
                        || self.new_presets.last().copied() == self.last_sector);
                if self.pressed != Some(Hit::Search) {
                    self.search.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                self.dragging = false;
                self.moved |= self.planet_list.scroll.release(self.pointer);
                self.moved |= self.list_scroll.release(self.pointer);
                self.moved |= self.stats_scroll.release(self.pointer);
                if let Some(grid) = &mut self.icon_grid {
                    self.moved |= grid.scroll.release(self.pointer);
                }
                let hit = self.hit(view);
                if self.pressed.take() == hit && !self.moved {
                    match hit {
                        Some(Hit::Back) => {
                            if self.icon_grid.is_some() {
                                self.icon_grid = None;
                            } else if self.stats_sector.is_some() {
                                self.stats_sector = None;
                            } else {
                                self.shown = false;
                                return Some(PlanetCommand::Closed);
                            }
                        }
                        Some(Hit::Research) => return Some(PlanetCommand::Research),
                        Some(Hit::Planet(id)) if id != self.state.planet => {
                            self.view_planet(id, view);
                            return Some(PlanetCommand::RememberPlanet(id));
                        }
                        Some(Hit::Rules) => {
                            return Some(PlanetCommand::CampaignRules(self.state.planet));
                        }
                        Some(Hit::Expand) => self.sectors_shown = !self.sectors_shown,
                        Some(Hit::Sector(key)) => {
                            self.selected = Some(key);
                            self.look_at(view.sector(key), view);
                        }
                        Some(Hit::Play) => return self.play_selected(view),
                        Some(Hit::Submission) => {
                            let sector = view.sector(self.selected.unwrap());
                            let link = view.presets.submissions.get_sector_thread(sector).unwrap();
                            return Some(PlanetCommand::ViewSubmission(link.to_owned()));
                        }
                        Some(Hit::Stats) => {
                            self.stats_sector = self.selected;
                            self.stats_scroll = ScrollPane::default();
                        }
                        Some(Hit::Rename) => {
                            let key = self.selected.unwrap();
                            menus.rename_sector(key, self.name(key, view));
                        }
                        Some(Hit::Icon) => {
                            self.icon_grid =
                                Some(icons::IconGrid::new(view, self.viewport, self.scale));
                        }
                        Some(Hit::Choice(id)) => self.choice = Some(id),
                        Some(Hit::Choose) => {
                            let id = self.choice.unwrap();
                            self.campaign_choice = false;
                            self.view_planet(id, view);
                            let start = view.planets.all[id as usize].get_start_sector().unwrap();
                            self.selected = Some(start.key);
                            self.look_at(start, view);
                            return Some(PlanetCommand::CampaignChosen(id));
                        }
                        Some(Hit::Abandon) => {
                            menus.confirm_sector_abandon(self.stats_sector.unwrap())
                        }
                        Some(Hit::IconEntry(index)) => {
                            let grid = self.icon_grid.take().unwrap();
                            return Some(grid.select(index, self.selected.unwrap()));
                        }
                        None if self.on_main_view(view) => {
                            if let Some(id) = self
                                .hovered_planet(view)
                                .filter(|&id| id != self.state.planet)
                            {
                                self.view_planet(id, view);
                                return Some(PlanetCommand::RememberPlanet(id));
                            }
                            if !self.new_presets.is_empty() {
                                return None;
                            }
                            if let Some(key) = self.hovered.filter(|key| {
                                self.can_select(view.sector(*key), view) || self.debug_select
                            }) {
                                if self.selected == Some(key)
                                    && self.last_click.is_some_and(|(previous, time)| {
                                        previous == key && self.interaction_time - time <= 0.4
                                    })
                                    && self.can_play(view.sector(key), view)
                                {
                                    self.last_click = None;
                                    return self.play_selected(view);
                                }
                                self.selected = Some(key);
                                self.last_click = Some((key, self.interaction_time));
                            }
                        }
                        _ => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                if self.campaign_choice {
                    return None;
                }
                if self.icon_grid.is_some() {
                    self.icon_grid = None;
                } else if self.stats_sector.is_some() {
                    self.stats_sector = None;
                } else if !self.search.focused() && self.back_closes() {
                    self.shown = false;
                    return Some(PlanetCommand::Closed);
                }
            }
            UiInput::Scroll { amount } => {
                if let Some(scroll) = self.scroll_target(view) {
                    scroll.wheel(0.0, amount);
                } else if self.on_main_view(view) && self.hit(view).is_none() {
                    let planet = &view.planets.all[self.state.planet as usize];
                    self.zoom = (self.zoom - amount / 10.0).clamp(planet.min_zoom, planet.max_zoom);
                }
            }
            _ => {}
        }
        None
    }
    fn draw_fitted_icon(
        &self,
        list: &mut DrawList,
        icon: &TextureRegion,
        [x, y]: [f32; 2],
        size: f32,
    ) {
        let fit = size * self.scale / icon.width.max(icon.height);
        list.color = WHITE;
        list.sprite(&icon.name, x, y, icon.width * fit, icon.height * fit, 0.0);
    }
    fn draw_resources(
        &self,
        list: &mut DrawList,
        sector: &Sector,
        view: &CampaignView<'_>,
        x: f32,
        y: f32,
    ) {
        for (index, key) in sector.info.resources.iter().enumerate() {
            if let Some(icon) = &view.content(key).ui_icon {
                let cx = x + (12.0 + index as f32 * 27.0) * self.scale;
                self.draw_fitted_icon(list, icon, [cx, y], 24.0);
            }
        }
    }
    fn button_state(&self, hit: Hit, bounds: Bounds, checked: bool) -> &'static str {
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        if self.pressed == Some(hit) && over {
            "down"
        } else if checked {
            "checked"
        } else if over {
            "over"
        } else {
            "up"
        }
    }
    fn action_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        metrics: &impl TextMetrics,
        hit: Hit,
        bounds: Bounds,
        label: &str,
        icon: &str,
        style: &str,
        enabled: bool,
    ) {
        let state = if enabled {
            self.button_state(hit, bounds, false)
        } else {
            "disabled"
        };
        styles
            .get(style)
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        let s = self.scale;
        let x = bounds.x + bounds.width / 2.0;
        let y = bounds.y + bounds.height / 2.0;
        let label_width = metrics.width(label, FontKind::Default, s);
        list.color = if enabled { WHITE } else { Color::GRAY };
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            icon_font(icon),
            [x - label_width / 2.0 - 2.0 * s, y],
        );
        let offset = if icon.ends_with("Small") { 14.0 } else { 18.0 };
        list.text(
            label,
            [x + offset * s, y],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        saves: &Saves,
        styles: &Styles,
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
        content_icons: &ContentIcons,
        metrics: &impl TextMetrics,
    ) {
        if !self.shown {
            return;
        }
        if self.mode != PlanetMode::Look {
            list.color = Pal::ACCENT;
            list.text(
                view.bundle.resolve(if self.mode == PlanetMode::Select {
                    "@sectors.select"
                } else {
                    "@sectors.launchselect"
                }),
                [self.viewport[0] / 2.0, self.viewport[1]],
                self.scale,
                0.0,
                align::CENTER | align::TOP,
                FontKind::Outline,
            );
        }
        self.action_button(
            list,
            styles,
            metrics,
            Hit::Back,
            self.footer(false),
            view.bundle.resolve("@back"),
            "left",
            "defaultt",
            true,
        );
        if self.mode == PlanetMode::Look {
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Research,
                self.footer(true),
                view.bundle.resolve("@techtree"),
                "tree",
                "defaultt",
                true,
            );
        }
        if self.mode != PlanetMode::Select {
            self.draw_planet_list(list, view, styles, atlas, metrics);
        }
        if self.has_sector_list(view) {
            self.draw_sector_list(list, view, saves, styles, atlas, content_icons, metrics);
        }
        if let Some(key) = self.selected {
            self.draw_selection_panel(list, key, view, styles, atlas, content_icons, metrics);
        }
        if let Some(key) = self.stats_sector {
            self.draw_stats(
                list,
                key,
                view,
                saves,
                styles,
                metrics,
                content_icons,
                atlas,
            );
        }
        if let Some(grid) = &mut self.icon_grid {
            grid.layout(styles, atlas);
        }
        if let Some(grid) = &self.icon_grid {
            self.draw_icon_grid(grid, list, view, styles, metrics);
        }
        if self.campaign_choice {
            styles.drawables["black9"].draw(
                list,
                Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
                self.scale,
                1.0,
            );
            list.color = WHITE;
            list.text(
                view.bundle.resolve("@campaign.select"),
                [self.viewport[0] / 2.0, self.viewport[1] - 36.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            for (i, id) in [Planets::SERPULO, Planets::EREKIR].into_iter().enumerate() {
                let p = &view.planets.all[id as usize];
                let b = self.choice_bounds(i);
                let state = self.button_state(Hit::Choice(id), b, self.choice == Some(id));
                styles
                    .get("togglet")
                    .drawable(state)
                    .unwrap()
                    .draw(list, b, self.scale, 1.0);
                let image = atlas.region(&format!("planets/{}", p.name));
                let title = metrics.line_height(FontKind::Outline, self.scale);
                let fit = ((b.width - 16.0 * self.scale) / image.width)
                    .min((b.height - title - 16.0 * self.scale) / image.height);
                list.color = WHITE;
                list.sprite(
                    &image.name,
                    b.x + b.width / 2.0,
                    b.y + (b.height - title) / 2.0,
                    image.width * fit,
                    image.height * fit,
                    0.0,
                );
                list.color = Pal::ACCENT;
                list.text(
                    &p.localized_name,
                    [b.x + b.width / 2.0, b.y + b.height - 20.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
            let key = self
                .choice
                .map(|id| format!("@campaign.{}", view.planets.all[id as usize].name))
                .unwrap_or("@campaign.none".into());
            list.color = WHITE;
            list.text_wrapped(
                view.bundle.resolve(&key),
                [
                    self.viewport[0] / 2.0,
                    self.choice_bounds(0).y - 8.0 * self.scale,
                ],
                440.0 * self.scale,
                self.scale,
                align::TOP | align::CENTER,
                FontKind::Outline,
            );
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Choose,
                self.choice_confirm(),
                view.bundle.resolve("@ok"),
                "ok",
                "defaultt",
                self.choice.is_some(),
            );
        }
    }
}
