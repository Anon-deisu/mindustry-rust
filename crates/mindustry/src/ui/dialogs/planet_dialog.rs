// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java
use super::{
    campaign_rules_dialog::CampaignRulesDialog, launch_loadout_dialog::{CampaignPane, LaunchLoadoutDialog},
    research_dialog::CampaignView, sector_select_dialog::SectorSelectDialog,
};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec3},
        scene::ui::{
            scroll_pane::DrawableMetrics,
            text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
            tooltip::{Tooltip, TooltipTarget},
        },
        settings::Settings,
    },
    content::Planets,
    ctype::{ContentRef, ContentType, ContentValue},
    game::{Saves, SectorInfo, SectorStatMap},
    graphics::{
        draw::{DrawList, FontKind, TextureRegion, align},
        g3d::{Camera3D, PlanetParams, PlanetRenderer, PlanetScene, planet_renderer::OUTLINE_RAD},
        pal::Pal,
    },
    maps::generators::{
        planet_generator::PlanetGenerator, world_generator::PlanetGeneratorRuntime,
    },
    type_::{Planet, Sector, SectorId},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{ContentIconSource, icon_code},
        menu_builder::MenuAssetSource,
    },
};
use std::time::Instant;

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
    /// The owner saves the active game before loading/launching and hides on successful completion.
    PlaySector {
        sector: SectorId,
        from: Option<SectorId>,
    },
    ConfigureLaunch {
        to: SectorId,
    },
    SectorSelected(SectorId),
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
    PlanetList,
    Rules,
    Expand,
    Search,
    SectorList,
    Sector(SectorId),
    Globe,
    SectorPanel,
    Play { sector: SectorId, has_base: bool },
    Stats,
    Rename,
    Icon,
    Choice(ContentId),
    Choose,
    Acknowledge,
    AcceptRename,
    Abandon,
    ConfirmAbandon,
    Cancel,
    IconEntry(usize),
}
#[derive(Clone)]
enum SectorIcon {
    None,
    Symbol(&'static str),
    Content(ContentValue),
}
struct IconGrid {
    cells: Vec<(SectorIcon, usize, f32)>,
    separators: Vec<f32>,
    width: f32,
    height: f32,
}
struct PlanetRow {
    id: ContentId,
    heading: bool,
    top: f32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum MapButton {
    Left,
    Right,
    Middle,
}
struct GlobeDrag {
    button: MapButton,
    origin: [f32; 2],
    tap: bool,
}
struct GlobeTap {
    button: MapButton,
    position: [f32; 2],
    time: Instant,
    count: u32,
}
enum SelectionLine {
    Text(String),
    Requirement(crate::game::Objective),
}
struct SectorPanel {
    bounds: Bounds,
    lines: Vec<SelectionLine>,
    stats: Option<Bounds>,
    play: Option<PlayButton>,
}
struct PlayButton {
    bounds: Bounds,
    hit: Hit,
    label: &'static str,
    icon: &'static str,
}
// showStats constructs the labels when the dialog opens; only their geometry changes on resize.
struct StatsTable {
    title: &'static str,
    routes: Vec<String>,
    entries: Vec<(TextureRegion, String)>,
    columns: usize,
}
enum StatsRow {
    Text { top: f32, inset: f32, width: f32, text: String },
    Resources { top: f32 },
    Item { table: usize, index: usize, x: f32, label_x: f32, center: f32, scale: f32 },
}

struct StatsLayout {
    rows: Vec<StatsRow>,
    height: f32,
}

const ICONS: &[&str] = &[
    "effect",
    "power",
    "logic",
    "units",
    "liquid",
    "production",
    "defense",
    "turret",
    "distribution",
    "crafting",
    "settings",
    "cancel",
    "zoom",
    "ok",
    "star",
    "home",
    "pencil",
    "up",
    "down",
    "left",
    "right",
    "hammer",
    "warning",
    "tree",
    "admin",
    "map",
    "modePvp",
    "terrain",
    "modeSurvival",
    "commandRally",
    "commandAttack",
];
const PROJECTION_ICONS: &[&str] = &[
    "effect",
    "power",
    "logic",
    "units",
    "liquid",
    "production",
    "defense",
    "turret",
    "distribution",
    "crafting",
    "settings",
    "cancel",
    "zoom",
    "ok",
    "star",
    "home",
    "pencil",
    "up",
    "down",
    "left",
    "right",
    "hammer",
    "warning",
    "tree",
    "admin",
    "map",
    "modePvp",
    "terrain",
    "modeSurvival",
    "commandRally",
    "commandAttack",
    "lock",
    "none",
];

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
    pub search_text: String,
    pub new_presets: Vec<SectorId>,
    pub campaign_rules: CampaignRulesDialog,
    pub select_dialog: SectorSelectDialog,
    pub loadouts: LaunchLoadoutDialog,
    pub campaign_choice: bool,
    pub rework_notice: bool,
    pub stats_sector: Option<SectorId>,
    choice: Option<ContentId>,
    rename: Option<(SectorId, TextField)>,
    text_commands: Vec<TextFieldCommand>,
    icon_select: bool,
    icon_tip: Option<(SectorId, TooltipTarget)>,
    confirm_abandon: bool,
    search: TextField,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pick_camera: Option<Camera3D>,
    pressed: Option<Hit>,
    dragging: Option<GlobeDrag>,
    touches: [Option<[f32; 2]>; 2],
    pinch: Option<(f32, f32)>,
    planets_pane: CampaignPane,
    sectors_pane: CampaignPane,
    popup_pane: CampaignPane,
    planet_rows: Vec<PlanetRow>,
    sector_rows: Vec<(SectorId, Bounds)>,
    stats_tables: Vec<StatsTable>,
    panel_alpha: f32,
    seconds: f32,
    preset_show: f32,
    preset_announced: bool,
    last_sector: Option<SectorId>,
    last_click: Option<GlobeTap>,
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
            search_text: String::new(),
            new_presets: Vec::new(),
            campaign_rules: Default::default(),
            select_dialog: Default::default(),
            loadouts: Default::default(),
            campaign_choice: false,
            rework_notice: false,
            stats_sector: None,
            choice: None,
            rename: None,
            text_commands: Vec::new(),
            icon_select: false,
            icon_tip: None,
            confirm_abandon: false,
            search: TextField::default(),
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pick_camera: None,
            pressed: None,
            dragging: None,
            touches: [None; 2],
            pinch: None,
            planets_pane: CampaignPane::default(),
            sectors_pane: CampaignPane::default(),
            popup_pane: CampaignPane::default(),
            planet_rows: Vec::new(),
            sector_rows: Vec::new(),
            stats_tables: Vec::new(),
            panel_alpha: 1.0,
            seconds: 0.0,
            preset_show: 0.0,
            preset_announced: false,
            last_sector: None,
            last_click: None,
            required_loadouts: std::collections::HashMap::new(),
        }
    }
}
impl PlanetDialog {
    fn reset_search(&mut self) {
        self.search = TextField::default();
        self.search_text.clear();
        self.sectors_pane = CampaignPane::default();
        self.sector_rows.clear();
    }

    /// ResearchDialog.hidden rebuilds the planet UI without changing the selected sector.
    pub fn setup(&mut self) {
        self.reset_search();
        self.pick_camera = None;
        self.cancel_touch();
        self.planets_pane = CampaignPane::default();
        self.planet_rows.clear();
        self.icon_tip = None;
        self.last_click = None;
        self.close_stats();
        self.zoom = 1.0;
        self.state.zoom = 1.0;
        self.state.ui_alpha = 1.0;
    }
    pub fn projection_icon_names() -> &'static [&'static str] {
        PROJECTION_ICONS
    }
    pub fn required_launch_resources(&self, sector: SectorId) -> Option<&crate::type_::ItemSeq> {
        self.required_loadouts.get(&sector)
    }
    pub fn prepare_loadouts(
        &mut self,
        view: &CampaignView<'_>,
        registry: &crate::content::ContentRegistry,
        waves: &mut crate::game::Waves,
    textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>,
) -> Result<(), String> {
        self.required_loadouts.clear();
        for planet in &view.planets.all {
            for sector in &planet.sectors {
                let sector = &*sector.borrow();
                let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
                if let Some(required) = PlanetGeneratorRuntime::required_loadout(
                    planet,
                    sector,
                    preset,
                    &view.logic.world,
                    registry,
                    waves,
                    Planets::SUN,
                &crate::io::json_io::JsonReadContext { building: &|position| view.logic.world.current_build_ref(position), marker_textures: textures, unit_internal: &|reference| view.logic.units.resolve_unit_type(reference).internal },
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
    }
    pub fn pointer(&self) -> [f32; 2] {
        self.pointer
    }
    pub fn cancel_touch(&mut self) {
        self.touches = [None; 2];
        self.pinch = None;
        self.dragging = None;
        self.pressed = None;
        for pane in [&mut self.planets_pane, &mut self.sectors_pane, &mut self.popup_pane] {
            pane.pointer_up(self.pointer);
            pane.scroll.cancel();
            pane.scroll.fling_timer = 0.0;
            pane.scroll.panning = false;
        }
    }
    /// PlanetDialog has its own capture gesture listener. The world detector
    /// stops producing zoom gestures as soon as a dialog takes touch focus.
    pub fn touch_down(&mut self, pointer: usize, point: [f32; 2]) {
        self.touches[pointer] = Some(point);
        if let [Some(a), Some(b)] = self.touches {
            self.pinch = Some(((a[0] - b[0]).hypot(a[1] - b[1]), self.zoom));
            if let Some(drag) = &mut self.dragging {
                drag.tap = false;
            }
            self.pressed = None;
        }
    }
    pub fn touch_dragged(&mut self, pointer: usize, point: [f32; 2], planet: &Planet) -> bool {
        self.touches[pointer] = Some(point);
        if let (Some((initial, base)), [Some(a), Some(b)]) = (self.pinch, self.touches) {
            let distance = (a[0] - b[0]).hypot(a[1] - b[1]);
            self.zoom = (initial / distance * base).clamp(planet.min_zoom, planet.max_zoom);
            self.pointer = a;
            return true;
        }
        false
    }
    pub fn touch_up(&mut self, pointer: usize, point: [f32; 2], planet: &Planet) {
        self.touches[pointer] = None;
        self.pinch = None;
        if pointer == 0 && self.dragging.is_some() && planet.has_grid() {
            let hit = self.pick_camera.as_ref().and_then(|camera| {
                let mut hit = camera.mouse_ray(point[0], point[1])
                    .intersect_sphere(planet.position, OUTLINE_RAD * planet.radius)?;
                hit.sub(planet.position).rotate(Vec3::Y, planet.rotation(self.seconds)).nor();
                planet.sectors.iter().map(crate::type_::SectorRef::borrow)
                    .min_by(|a, b| a.tile.v.dst2(hit).total_cmp(&b.tile.v.dst2(hit)))
                    .map(|sector| sector.key)
            });
            self.set_hovered(hit);
        }
    }
    pub fn accepts_map_touches(&self) -> bool {
        self.shown && !self.loadouts.shown && !self.campaign_rules.shown
            && !self.campaign_choice && !self.rework_notice && !self.icon_select
            && self.stats_sector.is_none() && self.rename.is_none()
    }
    pub fn set_hovered(&mut self, sector: Option<SectorId>) {
        // PlanetDialog only picks through the planet view while it is the active dialog.
        self.hovered = sector.filter(|_| self.stats_sector.is_none() && !self.icon_select
            && self.rename.is_none() && !self.campaign_choice && !self.rework_notice);
    }
    /// Newly announced sectors are returned for the owner to persist `info.shown` immediately.
    pub fn show(
        &mut self,
        view: &CampaignView<'_>,
        settings: &Settings,
    ) -> Result<Vec<SectorId>, &'static str> {
        if view.logic.network_client {
            return Err("@map.multiplayer");
        }
        self.mode = PlanetMode::Look;
        if let Some(sector) = view.logic.state.rules.borrow().sector {
            self.state.planet = sector.planet;
        }
        if !self.selectable_planet(&view.planets.all[self.state.planet as usize], view) {
            self.state.planet = Planets::SERPULO;
        }
        self.selected = None;
        self.hovered = None;
        self.launch_sector = if view.logic.state.game_over {
            None
        } else {
            view.logic.state.rules.borrow().sector
        };
        self.launching = false;
        self.state.other_cam_pos = None;
        self.setup();
        self.rename = None;
        self.icon_select = false;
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
                    && view.unlocked(&preset.content_value())
            })
            .filter_map(|preset| {
                let key = preset.sector?;
                let sector = &*view.sector(key);
                (sector.preset == Some(preset.id())
                    && !sector.info.borrow().shown
                    && !sector.has_base(&view.logic.state))
                .then_some(key)
            })
            .collect();
        self.new_presets.extend(announced.iter().copied());
        if let Some(last) = view.planets.all[self.state.planet as usize].get_last_sector(settings) {
            self.last_sector = Some(last.key);
            if !self.new_presets.is_empty() {
                self.new_presets.push(last.key);
            }
            self.look_at(&last, view);
        }
        self.new_presets.reverse();
        self.shown = true;
        self.campaign_choice = !settings.get_bool_or("campaignselect", false)
            && !view.planets.all.iter().any(|planet| {
                planet
                    .sectors
                    .iter().map(crate::type_::SectorRef::borrow)
                    .any(|sector| sector.has_base(&view.logic.state))
            });
        self.choice = None;
        if self.campaign_choice {
            self.state.planet = Planets::SUN;
        }
        Ok(announced)
    }
    pub fn show_select(&mut self, launch: SectorId, view: &CampaignView<'_>) {
        self.setup();
        self.shown = true;
        self.mode = PlanetMode::Select;
        self.state.planet = launch.planet;
        self.launch_sector = Some(launch);
        self.selected = None;
        self.hovered = None;
        self.campaign_choice = false;
        self.new_presets.clear();
        self.look_at(&view.sector(launch), view);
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
        self.setup();
        self.shown = true;
        self.mode = PlanetMode::PlanetLaunch;
        self.panel_alpha = 0.0;
        self.state.other_cam_pos = None;
        self.preset_show = 0.0;
        self.preset_announced = false;
        self.launch_sector = Some(from);
        self.launch_candidates = candidates;
        self.selected = None;
        self.hovered = None;
        self.campaign_choice = false;
        self.new_presets.clear();
        self.launching = false;
        let mut unlocks = Vec::new();
        if self.launch_candidates.len() == 1 {
            self.state.planet = self.launch_candidates[0];
            self.state.other_cam_pos = Some(view.planets.all[from.planet as usize].position);
            self.state.other_cam_alpha = 0.0;
            self.last_sector = view.planets.all[self.state.planet as usize]
                .get_last_sector(settings).map(|sector| sector.key);
            let destination = view.planets.all[self.state.planet as usize]
                .get_start_sector()
                .unwrap();
            if let Some(id) = destination.preset {
                view.presets.all[id as usize].unlock(&mut crate::ctype::RuntimeUnlockContext {
                    state: &view.logic.state,
                    network_client: view.logic.network_client,
                    settings,
                    unlocked_event: |content| {
                        unlocks.push(crate::game::event_type::UnlockEvent::new(content))
                    },
                });
            }
            self.selected = Some(destination.key);
        }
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
            PlanetMode::Select => planet.id() == self.state.planet,
            PlanetMode::PlanetLaunch => self.launch_sector.is_some_and(|sector| {
                self.launch_candidates.contains(&planet.id())
                    || (sector.planet == planet.id() && planet.allow_self_sector_launch)
            }),
            PlanetMode::Look => {
                (planet.always_unlocked && planet.is_landable())
                    || planet
                        .sectors
                        .iter().map(crate::type_::SectorRef::borrow)
                        .any(|sector| sector.has_base(&view.logic.state))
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
            return view.unlocked(&preset.content_value())
                || preset.tech_node.as_ref().is_none_or(|node| {
                    let parent = node.borrow().parent;
                    parent.is_none_or(|parent| {
                        let content = view.tree.get(parent).content.clone();
                        let key = content.key();
                        view.unlocked(&content)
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
            |sector| super::launch_loadout_dialog::launch_items(view.logic, sector),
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
            !view.unlocked(&preset.content_value())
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
        let sector = &*view.sector(key);
        sector.name(
            &view.planets.all[key.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        )
    }
    fn name_with_icon(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
        content_icons: &dyn ContentIconSource,
    ) -> String {
        let info = sector.info.borrow();
        let mut label = if let Some(content) = &info.content_icon {
            content_icons.unicode_str(&view.content(content).name)
        } else if let Some(name) = &info.icon {
            icon_code(name).unwrap().to_string()
        } else {
            String::new()
        };
        if !label.is_empty() {
            label.push(' ');
        }
        label.push_str(&self.name(sector.key, view));
        label
    }
    pub fn look_at(&mut self, sector: &Sector, view: &CampaignView<'_>) {
        if sector.tile.corners.is_empty() {
            return;
        }
        self.state.planet = sector.planet;
        let planet = &view.planets.all[sector.planet as usize];
        self.state.cam_pos = sector.tile.v;
        self.state.cam_pos.rotate(Vec3::Y, -planet.rotation(self.seconds));
        self.zoom = self.zoom.clamp(planet.min_zoom, planet.max_zoom);
    }
    fn pan_to_sector(&mut self, key: SectorId, alpha: f32, view: &CampaignView<'_>) {
        let mut target = view.sector(key).tile.v;
        target.rotate(Vec3::Y, -view.planets.all[key.planet as usize].rotation(self.seconds))
            .set_length(self.state.cam_pos.len());
        self.state.cam_pos.slerp(target, alpha);
    }
    fn hover_planet(&self, view: &CampaignView<'_>) -> Option<ContentId> {
        let [x, y] = self.pointer;
        let ray = self.pick_camera.as_ref()?.mouse_ray(x, y);
        view.planets
            .all
            .iter()
            .filter(|planet| self.selectable_planet(planet, view))
            .filter_map(|planet| {
                let hit = ray.intersect_sphere(planet.position, OUTLINE_RAD * planet.radius)?;
                Some((planet.id(), hit.dst(ray.origin)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }
    fn view_planet(&mut self, planet: ContentId, view: &CampaignView<'_>) {
        self.state.planet = planet;
        self.selected = None;
        self.hovered = None;
        self.new_presets.clear();
        let p = &view.planets.all[planet as usize];
        self.zoom = self.zoom.clamp(p.min_zoom, p.max_zoom);
        // viewPlanet rebuilds the list with searchText, unlike setup().
        self.sectors_pane = CampaignPane::default();
        self.sector_rows.clear();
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
        if self.loadouts.shown {
            self.loadouts.act(delta_seconds);
        }
        self.planets_pane.scroll.act(delta_seconds);
        self.sectors_pane.scroll.act(delta_seconds);
        self.popup_pane.scroll.act(delta_seconds);
        let delta = delta_seconds * 60.0;
        if let Some(other) = self.state.other_cam_pos {
            self.state.other_cam_alpha = Mathf::lerp_delta(self.state.other_cam_alpha, 1.0, 0.05, delta);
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
            self.panel_alpha = Mathf::lerp_delta(self.panel_alpha, 1.0, 0.1, delta);
        }
        if let Some(key) = self.selected.filter(|_| self.launching) {
            self.pan_to_sector(key, 0.1, view);
        }
        let mut announcement = None;
        if let Some(key) = self.new_presets.last().copied() {
            self.preset_show += delta;
            self.pan_to_sector(key, 0.11, view);
            self.zoom = 0.75;
            if self.preset_show >= 20.0
                && !self.preset_announced
                && self.new_presets.len() > 1
            {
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
        if !planet.has_grid() && planet.is_landable() {
            self.hovered = Some(planet.sectors[0].borrow().key);
            self.selected = self.hovered;
        }
        if let Some(key) = self.selected {
            if !view.sector(key).has_base(&view.logic.state) {
                if self.stats_sector == Some(key) {
                    self.close_stats();
                    self.sectors_pane = CampaignPane::default();
                }
                // A lost base can still be inspected for a new launch in Look mode.
                if self.mode == PlanetMode::Select && !self.icon_select && self.rename.is_none() {
                    self.selected = None;
                }
            }
        }
        self.state.zoom = Mathf::lerp_delta(self.state.zoom, self.zoom, 0.4, delta);
        self.state.ui_alpha = Mathf::lerp_delta(
            self.state.ui_alpha, if self.state.zoom < 1.9 { 1.0 } else { 0.0 }, 0.1, delta,
        );
        announcement
    }
    pub fn add_overlays(&self, scene: &mut PlanetScene, view: &CampaignView<'_>, time: f32) {
        let planet = &view.planets.all[self.state.planet as usize];
        if !planet.has_grid() {
            return;
        }
        for sector in planet.sectors.iter().filter(|_| self.state.ui_alpha > 0.01) {
            let sector = &*sector.borrow();
            if self.selected == Some(sector.key) {
                continue;
            }
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            if !self.can_select(sector, view) && !sector.unlocked(&view.logic.state, preset) {
                scene.add_overlay(
                    planet,
                    PlanetRenderer::fill(
                        planet,
                        sector,
                        Color {
                            a: 0.7 * self.state.ui_alpha,
                            ..Color::BLACK
                        },
                        -0.001,
                    ),
                    true,
                );
                continue;
            }
            let color = if sector.has_base(&view.logic.state) {
                let mut color = rgba(0xffd37fff);
                if sector.has_enemy_base(&view.logic.state, preset) {
                    color.lerp(rgba(0xf25555ff), 0.5);
                }
                Some(color)
            } else if let Some(preset) = preset.filter(|preset| preset.require_unlock) {
                Some(if view.unlocked(&preset.content_value()) {
                    let mut color = rgba(0x4d4e58ff);
                    color.lerp(WHITE, Mathf::absin(view.logic.time.time, 10.0, 1.0));
                    color
                } else {
                    Color::GRAY
                })
            } else if sector.has_enemy_base(&view.logic.state, preset) {
                Some(rgba(0xf25555ff))
            } else {
                None
            };
            if let Some(mut color) = color {
                color.mul(0.8);
                color.a = self.state.ui_alpha;
                scene.add_overlay(
                    planet,
                    if !sector.is_captured(&view.logic.state, view.logic.network_client)
                        && preset.is_some_and(|preset| preset.show_hidden)
                    {
                        PlanetRenderer::draw_special_selection(planet, sector, color, 0.026, -0.001)
                    } else {
                        PlanetRenderer::draw_selection(planet, sector, color, 0.026, -0.001)
                    },
                    true,
                );
            }
        }
        let hover_color = Color {
            a: 0.5 * self.state.ui_alpha,
            ..rgba(0xffd37fff)
        };
        if let Some(current) = view.logic.state.rules.borrow().sector.filter(|key| {
            key.planet == planet.id()
                && view
                    .sector(*key)
                    .is_being_played(&view.logic.state, view.logic.network_client)
        }) {
            scene.add_overlay(
                planet,
                PlanetRenderer::fill(planet, &view.sector(current), hover_color, -0.001),
                true,
            );
        }
        for (key, selected) in [(self.hovered, false), (self.selected, true)] {
            if let Some(key) = key {
                let sector = &*view.sector(key);
                if selected {
                    scene.add_overlay(
                        planet,
                        PlanetRenderer::draw_selection(
                            planet,
                            sector,
                            Color {
                                a: self.state.ui_alpha,
                                ..rgba(0xffd37fff)
                            },
                            0.04,
                            0.001,
                        ),
                        true,
                    );
                } else {
                    scene.add_overlay(
                        planet,
                        PlanetRenderer::fill(planet, sector, hover_color, -0.003),
                        true,
                    );
                }
                scene.add_overlay(
                    planet,
                    PlanetRenderer::draw_borders(
                        planet,
                        sector,
                        Color {
                            a: 0.3,
                            ..rgba(0xffd37fff)
                        },
                        self.state.ui_alpha,
                        time,
                    ),
                    true,
                );
            }
        }
        let mut launch_line = |from: SectorId, to: SectorId| {
            scene.add_over_projection(
                planet,
                PlanetRenderer::draw_arc(
                    planet, view.sector(from).tile.v, view.sector(to).tile.v,
                    Pal::ACCENT, Color { a: 0.0, ..Pal::ACCENT },
                    1.0, 80.0, 25, time, Some(0.006),
                ),
                false,
            );
        };
        if let Some(to) = self.hovered.or(self.selected) {
            let destination = &*view.sector(to);
            if !destination.has_base(&view.logic.state) && self.can_select(destination, view) {
                if let Some(from) = self.find_launcher(destination, view).filter(|from| *from != to) {
                    launch_line(from, to);
                }
            }
        }
        if let (PlanetMode::PlanetLaunch, Some(from), Some(to), None) =
            (self.mode, self.launch_sector, self.selected, self.hovered)
        {
            launch_line(from, to);
        }
        if self.state.ui_alpha <= 0.001 {
            return;
        }
        for sector in &planet.sectors {
            let sector = &*sector.borrow();
            if let Some(target) = sector.shield_target.filter(|target| {
                !sector.is_captured(&view.logic.state, view.logic.network_client)
                    && !view
                        .sector(*target)
                        .is_captured(&view.logic.state, view.logic.network_client)
            }) {
                let kind = planet.generator.as_ref().unwrap();
                if [sector, &*view.sector(target)].iter().any(|sector| {
                    PlanetGeneratorRuntime::allow_landing_kind(
                        kind,
                        planet,
                        sector,
                        &view.logic.state,
                        view.logic.network_client,
                        &view.logic.world,
                        &view.logic.units,
                    )
                }) {
                    let red = Color {
                        a: self.state.ui_alpha,
                        ..rgba(0xf25555ff)
                    };
                    scene.add_over_projection(
                        planet,
                        PlanetRenderer::draw_arc(
                            planet,
                            sector.tile.v,
                            view.sector(target).tile.v,
                            red,
                            Color {
                                a: red.a * 0.5,
                                ..red
                            },
                            0.3,
                            110.0,
                            25,
                            time,
                            Some(0.006),
                        ),
                        false,
                    );
                }
            }
            if !sector.has_base(&view.logic.state) {
                continue;
            }
            if planet.campaign_rules.sector_invasion {
                for enemy in sector.near().iter().map(|key| view.sector(*key)) {
                    let enemy = &*enemy;
                    let preset = enemy.preset.map(|id| &view.presets.all[id as usize]);
                    if enemy.has_enemy_base(&view.logic.state, preset)
                        && preset.is_none_or(|preset| !preset.require_unlock)
                    {
                        scene.add_over_projection(
                            planet,
                            PlanetRenderer::draw_arc(
                                planet,
                                enemy.tile.v,
                                sector.tile.v,
                                Color {
                                    a: self.state.ui_alpha,
                                    ..rgba(0xf25555ff)
                                },
                                Color::CLEAR,
                                0.24,
                                110.0,
                                25,
                                time,
                                Some(0.005),
                            ),
                            false,
                        );
                    }
                }
            }
            if let Some(selected) = self
                .selected
                .filter(|key| *key != sector.key && view.sector(*key).has_base(&view.logic.state))
            {
                let selected = &*view.sector(selected);
                if {
                    let info = sector.info.borrow();
                    info.destination == Some(selected.key) && info.any_exports()
                } {
                    scene.add_over_projection(
                        planet,
                        PlanetRenderer::draw_arc(
                            planet,
                            sector.tile.v,
                            selected.tile.v,
                            Color {
                                a: self.state.ui_alpha,
                                ..Color::GRAY
                            },
                            Color {
                                a: self.state.ui_alpha,
                                ..rgba(0xffd37fff)
                            },
                            0.4,
                            90.0,
                            25,
                            time,
                            None,
                        ),
                        false,
                    );
                }
                if {
                    let info = selected.info.borrow();
                    info.destination == Some(sector.key) && info.any_exports()
                } {
                    scene.add_over_projection(
                        planet,
                        PlanetRenderer::draw_arc(
                            planet,
                            selected.tile.v,
                            sector.tile.v,
                            Color {
                                a: self.state.ui_alpha,
                                ..Pal::PLACE
                            },
                            Color {
                                a: self.state.ui_alpha,
                                ..rgba(0xffd37fff)
                            },
                            0.4,
                            90.0,
                            25,
                            time,
                            None,
                        ),
                        false,
                    );
                }
            }
        }
    }
    pub fn populate_projections(
        &self,
        scene: &mut PlanetScene,
        view: &CampaignView<'_>,
        large_icon: impl Fn(&str) -> crate::graphics::draw::TextureRegion,
    ) {
        let planet = &view.planets.all[self.state.planet as usize];
        for sector in &planet.sectors {
            let sector = &*sector.borrow();
            if self.hovered == Some(sector.key) && self.state.ui_alpha <= 0.01 {
                continue;
            }
            let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
            let unlocked_preset = preset.filter(|preset| {
                preset.require_unlock && view.unlocked(&preset.content_value())
            });
            // Sector.icon() also supplies the preset icon on owned and hovered sectors.
            let preferred = {
                let info = sector.info.borrow();
                if let Some(content) = &info.content_icon {
                    view.content(content).ui_icon.clone()
                } else if let Some(name) = &info.icon {
                    Some(large_icon(name))
                } else {
                    unlocked_preset.and_then(|preset| preset.ui_icon.clone())
                }
            };
            let attacked = sector.is_attacked(&view.logic.state, view.logic.network_client);
            let icon = if self.hovered == Some(sector.key) {
                if sector.locked(&view.logic.state, preset)
                    && !self.can_select(sector, view)
                    && planet.generator.is_some()
                {
                    if preset.is_none() && !planet.allow_launch_to_numbered {
                        None
                    } else {
                        Some(large_icon("lock"))
                    }
                } else if attacked {
                    Some(large_icon("warning"))
                } else {
                    preferred
                }
            } else if attacked {
                Some(large_icon("warning"))
            } else if !sector.has_base(&view.logic.state)
                && preferred.is_none()
                && self.mode == PlanetMode::PlanetLaunch
                && preset.is_some_and(|preset| preset.show_hidden)
            {
                preset.and_then(|preset| preset.ui_icon.clone())
            } else if preset.is_some_and(|preset| {
                preset.require_unlock
                    && unlocked_preset.is_none()
                    && preset.tech_node.as_ref().is_some_and(|node| {
                        let parent = node.borrow().parent;
                        parent.is_none_or(|parent| view.node_unlocked(parent))
                    })
            }) {
                Some(large_icon("lock"))
            } else {
                preferred
            };
            if let Some(icon) = icon {
                let plane = PlanetRenderer::set_plane(planet, sector, scene.seconds);
                if !plane.front_facing(&scene.camera) {
                    continue;
                }
                let mut color = if attacked { rgba(0xffd37fff) } else { WHITE };
                if self.hovered == Some(sector.key) {
                    color = if attacked { Pal::REMOVE } else { WHITE };
                    color.lerp(Pal::ACCENT, Mathf::absin(view.logic.time.time, 5.0, 1.0));
                }
                color.a = self.state.ui_alpha;
                scene.add_projection(
                    &icon.name,
                    plane.quad(0.0, 0.0, 16.0, 16.0 * icon.height / icon.width),
                    color,
                );
            }
        }
    }
    pub fn draw_hover(
        &mut self,
        list: &mut DrawList,
        scene: &PlanetScene,
        view: &CampaignView<'_>,
        content_icons: &crate::ui::fonts::ContentIcons,
    ) {
        // PlanetDialog.getHoverPlanet uses the displayed camera even on gridless planets.
        self.pick_camera = Some(scene.camera.clone());
        let planet = &view.planets.all[self.state.planet as usize];
        if !planet.has_grid() {
            return;
        }
        if let Some(key) = self.hovered {
            let sector = &*view.sector(key);
            let p = scene.project_sector(planet, sector);
            let text = if self.can_select(sector, view) {
                format!("[accent][[ [white]{}[accent] ]", self.name(key, view))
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
            let color = list.color;
            list.color = Color { a: self.state.ui_alpha, ..WHITE };
            list.text(
                text,
                [p[0], p[1]],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
            list.color = color;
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
    fn layout_pane(
        pane: &mut CampaignPane,
        bounds: Bounds,
        height: f32,
        scale: f32,
        small: bool,
        atlas: &impl MenuAssetSource,
    ) {
        let metric = |name: &str| {
            let region = atlas.region(name);
            DrawableMetrics {
                min_width: region.width * scale,
                min_height: region.height * scale,
                ..Default::default()
            }
        };
        pane.scroll.disable = [true, false];
        pane.scroll.style.v_scroll = Some(metric(if small { "clear" } else { "scroll" }));
        pane.scroll.style.v_knob = Some(metric(if small {
            "scroll-knob-vertical-thin"
        } else {
            "scroll-knob-vertical-black"
        }));
        let old_max = pane.scroll.max[1];
        pane.layout(bounds, [bounds.width, height]);
        if pane.scroll.max[1] != old_max {
            pane.scroll.set_scroll(1, pane.scroll.amount[1]);
            pane.scroll.update_visual_scroll();
            pane.scroll.prepare_draw();
        }
    }
    fn layout_planets(
        &mut self, view: &CampaignView<'_>, metrics: &impl TextMetrics, atlas: &impl MenuAssetSource,
    ) {
        let s = self.scale;
        let mut top = 0.0;
        self.planet_rows.clear();
        for star in view.planets.all.iter().filter(|p| p.solar_system == p.id()) {
            let mut group = Vec::new();
            for planet in &view.planets.all {
                if planet.solar_system == star.id() && self.selectable_planet(planet, view) {
                    group.push(planet.id());
                }
            }
            if group.is_empty() {
                continue;
            }
            if !self.planet_rows.is_empty() {
                self.planet_rows.push(PlanetRow { id: star.id(), heading: true, top });
                top += metrics.line_height(FontKind::Default, s) + 20.0 * s;
            }
            top += 4.0 * s;
            for id in group {
                self.planet_rows.push(PlanetRow { id, heading: false, top });
                top += 40.0 * s;
            }
            top += 4.0 * s;
        }
        // Leave room for the campaign rules button and the bottom row.
        let height = top.min((self.viewport[1] - 116.0 * s).max(0.0));
        let bar = if height < top { atlas.region("scroll-knob-vertical-thin").width * s } else { 0.0 };
        let bounds = Bounds::new(0.0, self.viewport[1] - height, 208.0 * s + bar, height);
        Self::layout_pane(&mut self.planets_pane, bounds, top, s, true, atlas);
    }
    fn planet_row(&self, row: &PlanetRow) -> Bounds {
        let widget = self.planets_pane.widget();
        Bounds::new(
            widget.x + 4.0 * self.scale,
            widget.y + widget.height - row.top - 40.0 * self.scale,
            200.0 * self.scale, 40.0 * self.scale,
        )
    }
    fn rules_button(&self) -> Bounds {
        Bounds::new(0.0, self.planets_pane.bounds.y - 52.0 * self.scale, 208.0 * self.scale, 40.0 * self.scale)
    }
    fn has_sector_list(&self, view: &CampaignView<'_>) -> bool {
        self.mode != PlanetMode::PlanetLaunch
            && !(self.loadouts.mobile && self.viewport[1] > self.viewport[0])
            && view.planets.all[self.state.planet as usize].sectors.iter()
                .any(|sector| sector.borrow().has_base(&view.logic.state))
    }
    fn list_bounds(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] - 290.0 * self.scale,
            64.0 * self.scale,
            290.0 * self.scale,
            self.viewport[1] - 124.0 * self.scale,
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
    fn sectors<'a>(&self, view: &'a CampaignView<'_>, saves: &Saves) -> Vec<std::cell::Ref<'a, Sector>> {
        let query = self.search_text.to_lowercase();
        let mut all: Vec<_> = view.planets.all[self.state.planet as usize]
            .sectors
            .iter().map(crate::type_::SectorRef::borrow)
            .filter(|sector| {
                sector.has_base(&view.logic.state)
                    && (query.is_empty() || self.name(sector.key, view).to_lowercase().contains(&query))
            })
            .collect();
        all.sort_by_key(|sector| {
            let played = saves.slot(sector.save.unwrap()).meta.as_ref().unwrap().time_played;
            (
                !sector.is_attacked(&view.logic.state, view.logic.network_client),
                (played as i32).wrapping_neg(),
            )
        });
        all
    }
    fn panel(
        &self, sector: &Sector, view: &CampaignView<'_>, metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
    ) -> SectorPanel {
        let has_base = sector.has_base(&view.logic.state);
        let show_play = (has_base && self.mode == PlanetMode::Look)
            || self.can_select(sector, view)
            || sector.preset.is_some_and(|id| view.presets.all[id as usize].always_unlocked);
        let lines = self.selection_lines(sector, view);
        let s = self.scale;
        let portrait = self.viewport[1] > self.viewport[0];
        let y = if portrait { 58.0 * s } else { 2.0 * s };
        let measure = |text: &str| metrics.width(text, FontKind::Default, s);
        let rename = sector.preset.is_none_or(|id| !view.presets.all[id as usize].require_unlock);
        let mut width = measure(&self.name(sector.key, view)) + (if rename { 87.0 } else { 43.0 }) * s;
        for line in &lines {
            width = width.max(match line {
                SelectionLine::Text(text) => measure(text),
                SelectionLine::Requirement(objective) =>
                    measure(&format!("> {}", objective.display(view, content_icons))) + 27.0 * s,
            });
        }
        if sector.has_save() && !sector.info.borrow().resources.is_empty() {
            width = width.max(measure(view.bundle.resolve("@sectors.resources"))
                + (14.0 + sector.info.borrow().resources.len() as f32 * 27.0) * s);
        }
        let play = show_play.then(|| {
            let locked = self.is_locked(sector, view);
            let no_candidate = self.has_no_candidate(sector, view);
            let label = if self.mode == PlanetMode::Select {
                "@sectors.select"
            } else if sector.is_being_played(&view.logic.state, view.logic.network_client) {
                "@sectors.resume"
            } else if has_base {
                "@sectors.go"
            } else if locked {
                "@locked"
            } else if no_candidate {
                "@sectors.nolaunchcandidate"
            } else {
                "@sectors.launch"
            };
            width = width.max(170.0 * s).max(measure(view.bundle.resolve(label)) + 54.0 * s);
            (label, locked, no_candidate)
        });
        if portrait {
            width = width.max(408.0 * s);
        } else {
            width = width.max(230.0 * s);
        }
        let x = (self.viewport[0] - width) / 2.0;
        let play = play.map(|(label, locked, no_candidate)| PlayButton {
            bounds: Bounds::new(x, y, width, 54.0 * s),
            hit: if locked || no_candidate {
                Hit::SectorPanel
            } else {
                Hit::Play { sector: sector.key, has_base }
            },
            label,
            icon: if locked { "lock" } else { "play" },
        });
        let mut height = if show_play { 58.0 * s } else { 0.0 };
        let stats = has_base.then(|| Bounds::new(x, y + height, width, 40.0 * s));
        if has_base {
            height += 40.0 * s;
        }
        if sector.has_save() && !sector.info.borrow().resources.is_empty() {
            height += 32.0 * s;
        }
        height += (50.0 + lines.len() as f32 * 28.0) * s;
        SectorPanel { bounds: Bounds::new(x, y, width, height), lines, stats, play }
    }
    fn threat_label(sector: &Sector, view: &CampaignView<'_>) -> String {
        let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
        format!(
            "{} [accent]{}",
            view.bundle.resolve("@sectors.threat"),
            sector.display_threat(preset, |key| view.bundle.resolve(&format!("@{key}")).to_owned())
        )
    }
    fn selection_lines(&self, sector: &Sector, view: &CampaignView<'_>) -> Vec<SelectionLine> {
        use SelectionLine::{Requirement, Text};
        let mut lines = Vec::new();
        let planet = &view.planets.all[sector.planet as usize];
        let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
        if self.is_locked(sector, view) {
            lines.push(Text(view.bundle.resolve("@complete").into()));
            let node = preset.unwrap().tech_node.as_ref().unwrap();
            let count = node.borrow().objectives.len();
            for index in 0..count {
                let objective = node.borrow().objectives[index].clone();
                if !objective.complete(view) {
                    lines.push(Requirement(objective));
                }
            }
        } else if !sector.has_base(&view.logic.state) {
            lines.push(Text(Self::threat_label(sector, view)));
        }
        if sector.is_attacked(&view.logic.state, view.logic.network_client) {
            lines.push(Text(view.bundle.resolve("@sectors.underattack").into()));
        } else if sector.has_base(&view.logic.state)
            && planet.campaign_rules.sector_invasion
            && sector.near().iter().any(|key| {
                let other = &*view.sector(*key);
                let preset = other.preset.map(|id| &view.presets.all[id as usize]);
                other.has_enemy_base(&view.logic.state, preset)
                    && preset.is_none_or(|preset| !preset.require_unlock)
            })
        {
            lines.push(Text(view.bundle.resolve("@sectors.vulnerable").into()));
        } else if !sector.has_base(&view.logic.state)
            && sector.has_enemy_base(&view.logic.state, preset)
        {
            lines.push(Text(view.bundle.resolve("@sectors.enemybase").into()));
        }
        lines
    }
    fn popup(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 240.0 * self.scale,
            80.0 * self.scale,
            480.0 * self.scale,
            self.viewport[1] - 160.0 * self.scale,
        )
    }
    fn title_button(&self, panel: Bounds, rename: bool) -> Bounds {
        let side = 40.0 * self.scale;
        let right = panel.x + panel.width;
        Bounds::new(right - if rename { 2.0 * side } else { side }, panel.y + panel.height - side, side, side)
    }
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        if self.icon_select || self.rename.is_some() || self.stats_sector.is_some()
            || self.campaign_choice || self.rework_notice
        {
            return Vec::new();
        }
        self.icon_tip.iter().filter(|(key, _)| Some(*key) == self.selected)
            .map(|(_, target)| target.clone()).collect()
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
    fn abandon_popup(&self, view: &CampaignView<'_>, metrics: &impl TextMetrics) -> Bounds {
        let s = self.scale;
        let width = if self.loadouts.mobile { 400.0 } else { 500.0 } * s;
        let body = metrics.wrapped_height(
            view.bundle.resolve("@sector.abandon.confirm"), FontKind::Default, s, width,
        );
        let height = body + metrics.line_height(FontKind::Default, s) + 97.0 * s;
        Bounds::new(
            (self.viewport[0] - width) / 2.0 - 10.0 * s, (self.viewport[1] - height) / 2.0,
            width + 20.0 * s, height,
        )
    }
    fn abandon_button(&self, popup: Bounds, confirm: bool) -> Bounds {
        let s = self.scale;
        let x = self.viewport[0] / 2.0 + if confirm { 2.0 } else { -202.0 } * s;
        Bounds::new(x, popup.y + 8.0 * s, 200.0 * s, 54.0 * s)
    }
    fn abandon(&mut self) -> PlanetCommand {
        let sector = self.stats_sector.unwrap();
        self.close_stats();
        self.sectors_pane = CampaignPane::default();
        self.sector_rows.clear();
        self.last_click = None;
        PlanetCommand::AbandonSector(sector)
    }
    // UI.showTextInput: a single focused field and a pair of 120 x 54 buttons.
    fn rename_field(&self) -> Bounds {
        let s = self.scale;
        Bounds::new(self.viewport[0] / 2.0 - 200.0 * s, self.viewport[1] / 2.0 - 20.0 * s,
            400.0 * s, 50.0 * s)
    }
    fn rename_button(&self, accept: bool) -> Bounds {
        let s = self.scale;
        let offset = if accept { 4.0 } else { -124.0 };
        Bounds::new(self.viewport[0] / 2.0 + offset * s, self.viewport[1] / 2.0 - 90.0 * s,
            120.0 * s, 54.0 * s)
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if let Some((_, field)) = &self.rename {
            return field.focused().then(|| field.instance_id());
        }
        self.search.focused().then(|| self.search.instance_id())
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search.cancel_native_repeat(field_id);
        if let Some((_, field)) = &mut self.rename {
            field.cancel_native_repeat(field_id);
        }
    }
    pub(crate) fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    fn confirm_rename(&mut self) -> Option<PlanetCommand> {
        let (sector, field) = self.rename.as_ref().unwrap();
        if field.text_utf16().is_empty() {
            return None;
        }
        let command = PlanetCommand::RenameSector { sector: *sector, name: field.text().unwrap() };
        self.rename = None;
        self.sectors_pane = CampaignPane::default();
        self.sector_rows.clear();
        Some(command)
    }
    fn choice_description<'a>(&self, view: &'a CampaignView<'_>) -> &'a str {
        view.bundle.resolve(match self.choice {
            Some(Planets::SERPULO) => "@campaign.serpulo",
            Some(Planets::EREKIR) => "@campaign.erekir",
            _ => "@campaign.none",
        })
    }
    fn choice_bounds(&self, index: usize, view: &CampaignView<'_>, metrics: &impl TextMetrics) -> Bounds {
        let size = if self.loadouts.mobile {
            220.0
        } else {
            320.0
        } * self.scale;
        let description = metrics.wrapped_height(
            self.choice_description(view), FontKind::Outline, self.scale, 440.0 * self.scale,
        );
        let center = (self.viewport[1] + 64.0 * self.scale
            - metrics.line_height(FontKind::Default, self.scale)) / 2.0;
        Bounds::new(
            self.viewport[0] / 2.0 - size + index as f32 * size,
            center - (size - description) / 2.0,
            size,
            size,
        )
    }
    fn choice_confirm(&self) -> Bounds {
        let width = if self.rework_notice { 280.0 } else { 300.0 } * self.scale;
        Bounds::new(
            (self.viewport[0] - width) / 2.0,
            8.0 * self.scale,
            width,
            64.0 * self.scale,
        )
    }
    fn icons(&self, view: &CampaignView<'_>) -> Vec<SectorIcon> {
        let mut icons = vec![SectorIcon::None];
        icons.extend(ICONS.iter().map(|name| SectorIcon::Symbol(name)));
        for item in &view.logic.world.items {
            if !item.is_hidden() && view.unlocked(&item.content_value()) {
                icons.push(SectorIcon::Content(item.content_value()));
            }
        }
        for liquid in &view.logic.world.liquids {
            if !liquid.is_hidden() && view.unlocked(&liquid.content_value()) {
                icons.push(SectorIcon::Content(liquid.content_value()));
            }
        }
        for block in view.logic.world.blocks.active() {
            if !block.is_hidden(
                &view.logic.state.rules.borrow(),
                Some(&view.logic.build_visibility()),
                view.logic.advanced_launch_pad_unlocked(),
            ) && view.unlocked(&block.content_value())
            {
                icons.push(SectorIcon::Content(block.content_value()));
            }
        }
        for unit in view.logic.units.unit_types.values() {
            if !unit.is_hidden() && view.unlocked(&unit.content_value()) {
                icons.push(SectorIcon::Content(unit.content_value()));
            }
        }
        for status in view.logic.units.status_effects.active() {
            if !status.is_hidden() && view.unlocked(&status.content_value()) {
                icons.push(SectorIcon::Content(status.content_value()));
            }
        }
        icons
    }
    fn icon_grid(&self, view: &CampaignView<'_>) -> IconGrid {
        let cols = ((self.viewport[0] / (52.0 * self.scale)) as usize).clamp(1, 20);
        let mut grid = IconGrid {
            cells: Vec::new(), separators: Vec::new(), width: cols as f32 * 48.0 * self.scale, height: 0.0,
        };
        let size = 48.0 * self.scale;
        let mut icons = self.icons(view).into_iter().peekable();
        let mut column = 0;
        // The first row group contains Icon.none and Vars.accessibleIcons.
        for group in std::iter::once(None).chain(
            super::icon_select_dialog::DEFAULT_CONTENT_ICONS.iter().copied().map(Some)
        ) {
            if group.is_some() {
                if column != 0 {
                    grid.height += size;
                    column = 0;
                }
                grid.separators.push(grid.height);
                grid.height += 3.0 * self.scale;
            }
            while let Some(icon) = icons.next_if(|icon| match icon {
                SectorIcon::Content(value) => group == Some(value.key().content_type),
                _ => group.is_none(),
            }) {
                grid.cells.push((icon, column, grid.height));
                column += 1;
                if column == cols {
                    column = 0;
                    grid.height += size;
                }
            }
        }
        if column != 0 {
            grid.height += size;
        }
        grid
    }
    fn icon_origin(&self, grid: &IconGrid) -> [f32; 2] {
        let widget = self.popup_pane.widget();
        [
            widget.x + (widget.width - grid.width - 19.0 * self.scale) / 2.0,
            widget.y + (widget.height + grid.height) / 2.0,
        ]
    }
    fn icon_bounds(&self, grid: &IconGrid, index: usize) -> Bounds {
        let [left, top] = self.icon_origin(grid);
        let (_, column, offset) = &grid.cells[index];
        let size = 48.0 * self.scale;
        Bounds::new(left + *column as f32 * size, top - offset - size, size, size)
    }
    fn icon_back(&self) -> Bounds {
        Bounds::new(
            (self.viewport[0] - 210.0 * self.scale) / 2.0, 8.0 * self.scale,
            210.0 * self.scale, 64.0 * self.scale,
        )
    }
    fn hit(
        &self, view: &CampaignView<'_>, metrics: &impl TextMetrics, content_icons: &dyn ContentIconSource,
    ) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.rework_notice {
            return self.choice_confirm().contains(x, y).then_some(Hit::Acknowledge);
        }
        if self.campaign_choice {
            for (i, id) in [Planets::SERPULO, Planets::EREKIR].into_iter().enumerate() {
                if self.choice_bounds(i, view, metrics).contains(x, y) {
                    return Some(Hit::Choice(id));
                }
            }
            return (self.choice.is_some() && self.choice_confirm().contains(x, y))
                .then_some(Hit::Choose);
        }
        if self.confirm_abandon {
            let popup = self.abandon_popup(view, metrics);
            return if self.abandon_button(popup, true).contains(x, y) {
                Some(Hit::ConfirmAbandon)
            } else if self.abandon_button(popup, false).contains(x, y) {
                Some(Hit::Cancel)
            } else {
                None
            };
        }
        if let Some((_, field)) = &self.rename {
            return if self.rename_button(true).contains(x, y) && !field.text_utf16().is_empty() {
                Some(Hit::AcceptRename)
            } else if self.rename_button(false).contains(x, y) {
                Some(Hit::Cancel)
            } else {
                None
            };
        }
        if self.icon_select {
            if self.icon_back().contains(x, y) {
                return Some(Hit::Back);
            }
            if self.popup_pane.area().contains(x, y) {
                let grid = self.icon_grid(view);
                return (0..grid.cells.len())
                    .find(|&i| self.icon_bounds(&grid, i).contains(x, y))
                    .map(Hit::IconEntry);
            }
            return None;
        }
        if self.stats_sector.is_some() {
            return if self.popup_button(false).contains(x, y) {
                Some(Hit::Back)
            } else if self.popup_button(true).contains(x, y) {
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
        if self.mode != PlanetMode::Select {
            if self.planets_pane.bounds.contains(x, y) {
                for row in &self.planet_rows {
                    if !row.heading && self.planet_row(row).contains(x, y) {
                        return Some(Hit::Planet(row.id));
                    }
                }
                return Some(Hit::PlanetList);
            }
            let p = &view.planets.all[self.state.planet as usize];
            if p.allow_campaign_rules
                && self.mode != PlanetMode::PlanetLaunch
                && self.rules_button().contains(x, y)
            {
                return Some(Hit::Rules);
            }
        }
        if self.has_sector_list(view) {
            if self.list_button().contains(x, y) {
                return Some(Hit::Expand);
            }
            if self.sectors_shown && self.sectors_pane.bounds.contains(x, y) {
                if self.search.bounds.contains(x, y) {
                    return Some(Hit::Search);
                }
                let row = self.sector_rows.iter()
                    .find(|(_, bounds)| bounds.contains(x, y))
                    .map(|(key, _)| Hit::Sector(*key));
                // The results table is touchable even when no sector matches.
                return Some(row.unwrap_or(Hit::SectorList));
            }
        }
        if let Some(key) = self.selected {
            let sector = &*view.sector(key);
            let panel = self.panel(sector, view, metrics, content_icons);
            let p = panel.bounds;
            if p.contains(x, y) {
                if let Some(play) = panel.play.filter(|play| play.bounds.contains(x, y)) {
                    return Some(play.hit);
                }
                if self.title_button(p, false).contains(x, y) {
                    return Some(Hit::Icon);
                }
                if self.title_button(p, true).contains(x, y)
                    && sector.preset.is_none_or(|id| !view.presets.all[id as usize].require_unlock)
                {
                    return Some(Hit::Rename);
                }
                if panel.stats.is_some_and(|b| b.contains(x, y)) {
                    return Some(Hit::Stats);
                }
                // The panel, including a disabled play button, is above the globe.
                return Some(Hit::SectorPanel);
            }
        }
        Some(Hit::Globe)
    }
    fn play_selected(&mut self, view: &CampaignView<'_>) -> Option<PlanetCommand> {
        let key = self.selected?;
        let sector = &*view.sector(key);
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
        if !sector.has_base(&view.logic.state) {
            return Some(PlanetCommand::ConfigureLaunch { to: key });
        }
        Some(PlanetCommand::PlaySector {
            sector: key,
            from: None,
        })
    }

    /// PlanetDialog.play saves first: SectorInfo.prepare refreshes the active
    /// sector's best core before findLauncher and the loadout size check.
    pub fn launch_configuration(&self, to: SectorId, view: &CampaignView<'_>) -> Option<(SectorId, ContentRef)> {
        let sector = view.sector(to);
        let from = self.find_launcher(&sector, view)?;
        let core = if sector.allow_launch_schematics(
            &view.planets.all[to.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        ) {
            view.sector(from).info.borrow().best_core_type.clone()
        } else {
            view.planets.all[from.planet as usize].default_core.clone()
        };
        Some((from, core))
    }
    fn release_search(&mut self, metrics: &impl TextMetrics) {
        if self.search.focused() {
            self.search.text_input(&TextFieldInput::ImeCancel, metrics);
            self.search.set_focused(false);
        }
    }
    fn input_search(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> bool {
        let response = self.search.input(event, metrics);
        self.text_commands.extend(response.commands.into_iter().filter_map(|command| match command {
            TextFieldCommand::Typed(_) => None,
            TextFieldCommand::TraverseFocus { .. } => Some(TextFieldCommand::OnscreenKeyboard(false)),
            command => Some(command),
        }));
        if response.changed {
            self.search_text = self.search.text().unwrap();
            self.sectors_pane.scroll.set_scroll(1, 0.0);
            self.sectors_pane.scroll.update_visual_scroll();
            self.sector_rows.clear();
        }
        response.handled
    }
    /// PlanetMap only acts when this dialog, not a child or search field,
    /// is the original scene keyboard target.
    pub fn close_from_binding(&mut self) -> (bool, Option<PlanetCommand>) {
        if self.campaign_choice || self.rework_notice || self.confirm_abandon || self.rename.is_some()
            || self.icon_select || self.stats_sector.is_some() || self.search.focused()
        {
            return (false, None);
        }
        if self.new_presets.len() > 1 {
            self.new_presets.truncate(1);
            (true, None)
        } else if self.selected.is_some() {
            self.selected = None;
            (true, None)
        } else {
            self.shown = false;
            (true, Some(PlanetCommand::Closed))
        }
    }
    fn pane_at_pointer(&mut self, view: &CampaignView<'_>) -> Option<&mut CampaignPane> {
        let [x, y] = self.pointer;
        if self.confirm_abandon || self.rename.is_some() || self.campaign_choice || self.rework_notice {
            return None;
        }
        if self.icon_select || self.stats_sector.is_some() {
            return self.popup_pane.bounds.contains(x, y).then_some(&mut self.popup_pane);
        }
        if self.sectors_shown && self.has_sector_list(view) && self.sectors_pane.bounds.contains(x, y) {
            return Some(&mut self.sectors_pane);
        }
        if self.mode != PlanetMode::Select && self.planets_pane.bounds.contains(x, y) {
            return Some(&mut self.planets_pane);
        }
        None
    }
    fn globe_tap(&mut self, button: MapButton, view: &CampaignView<'_>) -> Option<PlanetCommand> {
        let now = Instant::now();
        let count = self.last_click.as_ref().filter(|tap| {
            tap.button == button && now.duration_since(tap.time).as_secs_f32() <= 0.4
                && (self.pointer[0] - tap.position[0]).abs() < 20.0
                && (self.pointer[1] - tap.position[1]).abs() < 20.0
        }).map_or(1, |tap| tap.count + 1);
        self.last_click = Some(GlobeTap { button, position: self.pointer, time: now, count });
        // The planet capture listener runs before mainView's left-button sector listener.
        if let Some(id) = self.hover_planet(view).filter(|id| *id != self.state.planet) {
            self.view_planet(id, view);
            return Some(PlanetCommand::RememberPlanet(id));
        }
        if button != MapButton::Left || !self.new_presets.is_empty() {
            return None;
        }
        let key = self.hovered?;
        let sector = view.sector(key);
        if count == 2 && self.selected == Some(key) && self.can_play(&sector, view) {
            return self.play_selected(view);
        }
        if self.can_select(&sector, view) {
            self.selected = Some(key);
        }
        None
    }
    pub fn input(
        &mut self,
        event: UiInput,
        view: &CampaignView<'_>,
        _saves: &Saves,
        metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
    ) -> Option<PlanetCommand> {
        if self.confirm_abandon && matches!(&event, UiInput::KeyEnter | UiInput::KeyShiftEnter) {
            return Some(self.abandon());
        }
        if self.rename.is_some() {
            if matches!(&event, UiInput::KeyEnter | UiInput::KeyShiftEnter
                | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
            {
                return self.confirm_rename();
            }
            if let UiInput::PointerMoved { x, y } = &event {
                self.pointer = [*x, *y];
            }
            let bounds = self.rename_field();
            let (_, field) = self.rename.as_mut().unwrap();
            field.set_bounds(bounds, metrics);
            let response = field.input(&event, metrics);
            self.text_commands.extend(response.commands.into_iter().filter_map(|command| match command {
                TextFieldCommand::Typed(_) => None,
                TextFieldCommand::TraverseFocus { .. } => Some(TextFieldCommand::OnscreenKeyboard(false)),
                command => Some(command),
            }));
            if response.handled || matches!(&event, UiInput::Scroll { .. }) {
                self.pressed = None;
                return None;
            }
        }
        // PlanetDialog's key listener only acts when the dialog itself owns
        // keyboard focus. A press outside the field is routed to its own actor.
        if self.search.focused() && !matches!(&event, UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown) {
            if let UiInput::PointerMoved { x, y } = &event {
                self.pointer = [*x, *y];
            }
            if matches!(&event, UiInput::KeyEscape) || self.input_search(&event, metrics) {
                self.pressed = None;
                return None;
            }
        }
        match event {
            UiInput::PointerMoved { x, y } => {
                let dx = x - self.pointer[0];
                let dy = y - self.pointer[1];
                self.pointer = [x, y];
                for pane in [&mut self.planets_pane, &mut self.sectors_pane, &mut self.popup_pane] {
                    if pane.pointer_moved(self.pointer) {
                        self.pressed = None;
                        return None;
                    }
                }
                if let Some(drag) = &mut self.dragging {
                    drag.tap &= (x - drag.origin[0]).abs() < 20.0 && (y - drag.origin[1]).abs() < 20.0;
                    if (dx == 0.0 && dy == 0.0) || self.pinch.is_some()
                        || (!self.new_presets.is_empty() && self.new_presets.last().copied() != self.last_sector)
                    {
                        return None;
                    }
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
                }
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                let button = match event {
                    UiInput::PointerRightDown => MapButton::Right,
                    UiInput::PointerMiddleDown => MapButton::Middle,
                    _ => MapButton::Left,
                };
                let hit = self.hit(view, metrics, content_icons);
                if self.pinch.is_some() {
                    return None;
                }
                self.dragging = (hit == Some(Hit::Globe)).then_some(GlobeDrag {
                    button, origin: self.pointer, tap: true,
                });
                self.pressed = if button == MapButton::Left { hit } else { None };
                if self.pressed == Some(Hit::Search) {
                    let [x, y] = self.pointer;
                    self.search.input(&UiInput::PointerMoved { x, y }, metrics);
                    self.input_search(&UiInput::PointerDown, metrics);
                } else {
                    self.release_search(metrics);
                    let point = self.pointer;
                    if button == MapButton::Left && self.pane_at_pointer(view).is_some_and(|p| p.pointer_down(point)) {
                        self.pressed = None;
                    }
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                let button = match event {
                    UiInput::PointerRightUp => MapButton::Right,
                    UiInput::PointerMiddleUp => MapButton::Middle,
                    _ => MapButton::Left,
                };
                let hit = self.hit(view, metrics, content_icons);
                if let Some(drag) = self.dragging.take() {
                    self.pressed = None;
                    if drag.tap && drag.button == button && hit == Some(Hit::Globe) {
                        return self.globe_tap(button, view);
                    }
                    return None;
                }
                if button != MapButton::Left {
                    return None;
                }
                for pane in [&mut self.planets_pane, &mut self.sectors_pane, &mut self.popup_pane] {
                    if pane.pointer_up(self.pointer) {
                        self.pressed = None;
                    }
                }
                if self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Back) => {
                            if self.icon_select {
                                self.icon_select = false;
                            } else if self.stats_sector.is_some() {
                                self.close_stats();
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
                            self.last_click = None;
                            self.selected = Some(key);
                            self.look_at(&view.sector(key), view);
                        }
                        Some(Hit::Play { .. }) => return self.play_selected(view),
                        Some(Hit::Stats) => {
                            let key = self.selected.unwrap();
                            self.stats_tables = self.item_tables(&view.sector(key), view, content_icons);
                            self.stats_sector = Some(key);
                            self.popup_pane = CampaignPane::default();
                        }
                        Some(Hit::Rename) => {
                            let sector = self.selected.unwrap();
                            let name = self.name(sector, view);
                            let mut field = TextField::new(&name, metrics);
                            field.max_length = 32;
                            field.scale = self.scale;
                            field.set_focused(true);
                            field.set_cursor_position(name.encode_utf16().count());
                            field.set_bounds(self.rename_field(), metrics);
                            field.input(&UiInput::PointerMoved { x: self.pointer[0], y: self.pointer[1] }, metrics);
                            self.rename = Some((sector, field));
                        }
                        Some(Hit::Icon) => {
                            self.icon_select = true;
                            self.popup_pane = CampaignPane::default();
                        }
                        Some(Hit::Choice(id)) => self.choice = Some(id),
                        Some(Hit::Acknowledge) => self.rework_notice = false,
                        Some(Hit::Choose) => {
                            let id = self.choice.unwrap();
                            self.campaign_choice = false;
                            self.view_planet(id, view);
                            let start = view.planets.all[id as usize].get_start_sector().unwrap();
                            self.selected = Some(start.key);
                            self.look_at(&start, view);
                            return Some(PlanetCommand::CampaignChosen(id));
                        }
                        Some(Hit::AcceptRename) => return self.confirm_rename(),
                        Some(Hit::Abandon) => self.confirm_abandon = true,
                        Some(Hit::ConfirmAbandon) => return Some(self.abandon()),
                        Some(Hit::Cancel) => {
                            self.rename = None;
                            self.confirm_abandon = false;
                        }
                        Some(Hit::IconEntry(index)) => {
                            let sector = self.selected.unwrap();
                            self.icon_select = false;
                            self.sectors_pane = CampaignPane::default();
                            self.sector_rows.clear();
                            return Some(match &self.icons(view)[index] {
                                SectorIcon::None => PlanetCommand::SetSectorIcon {
                                    sector,
                                    icon: None,
                                    content: None,
                                },
                                SectorIcon::Symbol(icon) => PlanetCommand::SetSectorIcon {
                                    sector,
                                    icon: Some((*icon).into()),
                                    content: None,
                                },
                                SectorIcon::Content(content) => PlanetCommand::SetSectorIcon {
                                    sector,
                                    icon: None,
                                    content: Some(content.clone()),
                                },
                            });
                        }
                        _ => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                if self.campaign_choice || self.rework_notice {
                    return None;
                }
                if self.confirm_abandon {
                    self.confirm_abandon = false;
                } else if self.rename.is_some() {
                    self.rename = None;
                } else if self.icon_select {
                    self.icon_select = false;
                } else if self.stats_sector.is_some() {
                    self.close_stats();
                } else {
                    return self.close_from_binding().1;
                }
            }
            UiInput::Scroll { amount } => {
                if let Some(pane) = self.pane_at_pointer(view) {
                    pane.scroll.wheel(0.0, amount);
                } else if !self.campaign_choice && !self.rework_notice && !self.icon_select && self.stats_sector.is_none() {
                    let planet = &view.planets.all[self.state.planet as usize];
                    self.zoom = (self.zoom + amount / 10.0).clamp(planet.min_zoom, planet.max_zoom);
                }
            }
            _ => {}
        }
        None
    }
    fn button(
        &self, list: &mut DrawList, b: Bounds, label: &str, styles: &Styles, hit: Hit,
        atlas: &impl MenuAssetSource,
    ) {
        let disabled = hit == Hit::Choose && self.choice.is_none();
        let checked = matches!(hit, Hit::Choice(id) if self.choice == Some(id));
        let over = b.contains(self.pointer[0], self.pointer[1]);
        let state = if disabled {
            "disabled"
        } else if over && self.pressed == Some(hit) {
            "down"
        } else if checked { "checked" } else if over { "over" } else { "up" };
        let style = styles.get(match hit {
            Hit::Choice(_) => "togglet",
            Hit::Stats => "cleart",
            _ => "defaultt",
        });
        style.drawable(state).unwrap().draw(list, b, self.scale, 1.0);
        let icon = match hit {
            Hit::Back => Some("left"),
            Hit::Research => Some("tree"),
            Hit::Rules => Some("bookSmall"),
            Hit::Stats => Some("info"),
            Hit::Choose | Hit::ConfirmAbandon => Some("ok"),
            Hit::Abandon | Hit::Cancel => Some("cancel"),
            _ => None,
        };
        list.color = WHITE;
        let y = b.y + b.height / 2.0;
        let size = icon.map_or(0.0, |name| {
            let font = if name.ends_with("Small") { FontKind::Default } else { FontKind::Icon };
            let glyph = icon_code(name).unwrap();
            let size = atlas.glyph_min_size(glyph, font);
            crate::ui::icon_draw::centered_font(list, glyph, font, [b.x + 8.0 * self.scale + size / 2.0, y]);
            size
        });
        list.color = style.color(if disabled { "disabledFontColor" } else { "fontColor" }).unwrap();
        list.text(
            label,
            [b.x + (b.width + size) / 2.0, y],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.color = WHITE;
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        saves: &Saves,
        styles: &Styles,
        metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
        atlas: &impl MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        let s = self.scale;
        if self.mode != PlanetMode::Look {
            list.color = Pal::ACCENT;
            list.text(
                view.bundle.resolve(if self.mode == PlanetMode::Select {
                    "@sectors.select"
                } else {
                    "@sectors.launchselect"
                }),
                [self.viewport[0] / 2.0, self.viewport[1]], s, 0.0, align::TOP, FontKind::Outline,
            );
        }
        self.button(
            list,
            self.footer(false),
            view.bundle.resolve("@back"),
            styles,
            Hit::Back, atlas,
        );
        if self.mode == PlanetMode::Look {
            self.button(
                list,
                self.footer(true),
                view.bundle.resolve("@techtree"),
                styles,
                Hit::Research, atlas,
            );
        }
        if self.mode != PlanetMode::Select {
            self.layout_planets(view, metrics, atlas);
            let area = self.planets_pane.area();
            let widget = self.planets_pane.widget();
            list.push_clip(area.rect());
            styles.drawables["black"].draw(list, area, s, 1.0);
            for row in &self.planet_rows {
                let planet = &view.planets.all[row.id as usize];
                if row.heading {
                    list.color = WHITE;
                    list.text(
                        &planet.localized_name,
                        [widget.x + 10.0 * s, widget.y + widget.height - row.top - 10.0 * s],
                        s, 0.0, align::LEFT | align::TOP, FontKind::Default,
                    );
                    continue;
                }
                let b = self.planet_row(row);
                let over = b.contains(self.pointer[0], self.pointer[1]);
                let state = if over && self.pressed == Some(Hit::Planet(row.id)) {
                    "down"
                } else if self.state.planet == row.id {
                    "checked"
                } else if over { "over" } else { "up" };
                styles.get("flatTogglet").drawable(state).unwrap().draw(list, b, s, 1.0);
                let glyph = icon_code(&planet.icon).unwrap_or_else(|| icon_code("commandRallySmall").unwrap());
                let size = atlas.glyph_min_size(glyph, FontKind::Default);
                let y = b.y + b.height / 2.0;
                list.color = planet.icon_color;
                crate::ui::icon_draw::centered_font(list, glyph, FontKind::Default, [b.x + 10.0 * s + size / 2.0, y]);
                list.text(
                    &planet.localized_name, [b.x + (b.width + size) / 2.0, y],
                    s, 0.0, align::CENTER, FontKind::Default,
                );
            }
            list.pop_clip();
            self.planets_pane.draw_bar(list, styles, s, "smallPane");
            let planet = &view.planets.all[self.state.planet as usize];
            if planet.allow_campaign_rules && self.mode != PlanetMode::PlanetLaunch {
                self.button(
                    list,
                    self.rules_button(),
                    view.bundle.resolve("@campaign.difficulty"),
                    styles,
                    Hit::Rules, atlas,
                );
            }
        }
        let planet = &view.planets.all[self.state.planet as usize];
        if self.has_sector_list(view) {
            let attacked = planet
                .sectors
                .iter().map(crate::type_::SectorRef::borrow)
                .filter(|sector| sector.is_attacked(&view.logic.state, view.logic.network_client))
                .count();
            let mut title = view.bundle.resolve("@sectorlist").to_owned();
            if attacked != 0 {
                title.push_str("\n[red]⚠[lightgray] ");
                title.push_str(&view.bundle.format(
                    "sectorlist.attacked", &[&format!("[red]{attacked}[]")],
                ));
            }
            let header = self.list_button();
            styles.get("squareTogglet")
                .drawable(if self.sectors_shown { "checked" } else { "up" }).unwrap()
                .draw(list, header, self.scale, 1.0);
            let arrow = icon_code(if self.sectors_shown { "upOpen" } else { "downOpen" }).unwrap();
            let size = atlas.glyph_min_size(arrow, FontKind::Icon);
            let x = header.x + 7.0 * self.scale;
            let y = header.y + header.height / 2.0;
            list.color = WHITE;
            crate::ui::icon_draw::centered(list, arrow, [x + size / 2.0, y]);
            list.text(
                title, [x + size, y], self.scale, 0.0, align::LEFT, FontKind::Default,
            );
            if self.sectors_shown {
                let pane = self.list_bounds();
                let sectors = self.sectors(view, saves);
                let warning_size = atlas.glyph_min_size(icon_code("warningSmall").unwrap(), FontKind::Default);
                let labels: Vec<_> = sectors.iter().map(|sector| {
                    let icon = if sector.is_attacked(&view.logic.state, view.logic.network_client) {
                        warning_size + 4.0 * s
                    } else if sector.preset.is_some_and(|id| view.presets.all[id as usize].require_unlock) {
                        28.0 * s
                    } else { 0.0 };
                    (self.name_with_icon(sector, view, content_icons), icon)
                }).collect();
                let row_heights = |width: f32| {
                    labels.iter().map(|(name, icon)| {
                        let available = width - 23.0 * s - icon;
                        let height = metrics.wrapped_height(name, FontKind::Default, s, available);
                        height.max((*icon - 4.0 * s).max(0.0)) + 12.0 * s
                    }).collect::<Vec<_>>()
                };
                let height = |rows: &[f32]| {
                    50.0 * s + if rows.is_empty() {
                        metrics.line_height(FontKind::Default, s) + 20.0 * s
                    } else {
                        rows.iter().sum::<f32>() + rows.len() as f32 * 6.0 * s
                    }
                };
                let mut heights = row_heights(pane.width);
                Self::layout_pane(&mut self.sectors_pane, pane, height(&heights), s, false, atlas);
                if self.sectors_pane.scroll.scroll[1] {
                    heights = row_heights(self.sectors_pane.area().width);
                    Self::layout_pane(&mut self.sectors_pane, pane, height(&heights), s, false, atlas);
                }
                let p = self.sectors_pane.widget();
                self.sector_rows.clear();
                styles.drawables["black8"].draw(list, pane, self.scale, 1.0);
                list.push_clip(self.sectors_pane.area().rect());
                // The search field and its results share the same ScrollPane.
                let glyph = icon_code("zoom").unwrap();
                let image_size = atlas.glyph_min_size(glyph, FontKind::Icon);
                let left = p.x + 12.0 * self.scale;
                let top = p.y + p.height;
                let field_x = left + image_size + 4.0 * self.scale;
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list, glyph, [left + image_size / 2.0, top - 25.0 * self.scale],
                );
                self.search.style = TextFieldStyle::from_style(styles.get("defaultField"), atlas, self.scale);
                self.search.scale = self.scale;
                self.search.set_bounds(Bounds::new(
                    field_x, top - 50.0 * self.scale, p.x + p.width - field_x, 50.0 * self.scale,
                ), metrics);
                self.search.draw(list, metrics, 1.0);
                if sectors.is_empty() {
                    list.color = WHITE;
                    list.text(
                        view.bundle.resolve("@none.found"),
                        [p.x + p.width / 2.0, top - 74.0 * self.scale],
                        self.scale, 0.0, align::CENTER, FontKind::Default,
                    );
                }
                let mut row_top = top - 53.0 * s;
                for (i, sector) in sectors.iter().enumerate() {
                    let row = Bounds::new(p.x, row_top - heights[i], p.width, heights[i]);
                    row_top = row.y - 6.0 * s;
                    self.sector_rows.push((sector.key, row));
                    styles.get("underlineb")
                        .drawable(if self.selected == Some(sector.key) { "checked" } else { "up" }).unwrap()
                        .draw(list, row, self.scale, 1.0);
                    let mut x = row.x + 13.0 * self.scale;
                    let y = row.y + row.height / 2.0;
                    list.color = WHITE;
                    if sector.is_attacked(&view.logic.state, view.logic.network_client) {
                        let warning = icon_code("warningSmall").unwrap();
                        let size = atlas.glyph_min_size(warning, FontKind::Default);
                        list.color = Pal::ACCENT;
                        list.color.lerp(
                            Pal::REMOVE, Mathf::absin(view.logic.time.global_time, 9.0, 1.0),
                        );
                        crate::ui::icon_draw::centered_font(
                            list, warning, FontKind::Default, [x + size / 2.0, y],
                        );
                        list.color = WHITE;
                        x += size + 4.0 * self.scale;
                    } else if let Some(preset) = sector.preset
                        .map(|id| &view.presets.all[id as usize])
                        .filter(|preset| preset.require_unlock)
                    {
                        let size = 24.0 * self.scale;
                        let icon = preset.ui_icon.as_ref().unwrap();
                        list.sprite(&icon.name, x + size / 2.0, y, size, size, 0.0);
                        x += size + 4.0 * self.scale;
                    }
                    list.text_wrapped(
                        &labels[i].0,
                        [x, y], row.x + row.width - 10.0 * self.scale - x,
                        self.scale, align::LEFT, FontKind::Default,
                    );
                }
                list.pop_clip();
                self.sectors_pane.draw_bar(list, styles, s, "defaultPane");
            }
        } else {
            self.release_search(metrics);
        }
        if let Some(key) = self.selected {
            let panel_start = list.commands.len();
            let sector = &*view.sector(key);
            let SectorPanel { bounds: p, lines, stats, play } = self.panel(sector, view, metrics, content_icons);
            let icon_button = self.title_button(p, false);
            match &mut self.icon_tip {
                Some((id, target)) if *id == key => target.bounds = icon_button,
                _ => self.icon_tip = Some((key, TooltipTarget {
                    tooltip: Tooltip::new(view.bundle.resolve("@sector.changeicon")),
                    bounds: icon_button,
                })),
            }
            styles.drawables["black6"].draw(list, p, self.scale, 1.0);
            list.color = rgba(0xffd37fff);
            list.text(
                self.name(key, view),
                [p.x + 8.0 * self.scale, p.y + p.height - 20.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.rect(
                p.x + 3.0 * self.scale,
                p.y + p.height - 43.0 * self.scale,
                p.width - 6.0 * self.scale,
                3.0 * self.scale,
            );
            let title_background = |list: &mut DrawList, b: Bounds, hit: Hit| {
                let state = if self.pressed == Some(hit) { "down" }
                    else if b.contains(self.pointer[0], self.pointer[1]) { "over" }
                    else { "up" };
                styles.get("clearNonei").drawable(state).unwrap().draw(list, b, s, 1.0);
                list.color = WHITE;
            };
            title_background(list, icon_button, Hit::Icon);
            if sector
                .preset
                .is_none_or(|id| !view.presets.all[id as usize].require_unlock)
            {
                title_background(list, self.title_button(p, true), Hit::Rename);
                crate::ui::icon_draw::centered_font(
                    list,
                    icon_code("pencilSmall").unwrap(),
                    FontKind::Default,
                    [
                        p.x + p.width - 60.0 * self.scale,
                        p.y + p.height - 20.0 * self.scale,
                    ],
                );
            }
            let info = sector.info.borrow();
            if let Some(icon) = info.content_icon
                .as_ref()
                .and_then(|key| view.content(key).ui_icon.as_ref())
            {
                list.sprite(
                    &icon.name,
                    p.x + p.width - 20.0 * self.scale,
                    p.y + p.height - 20.0 * self.scale,
                    24.0 * self.scale,
                    24.0 * self.scale,
                    0.0,
                );
            } else {
                crate::ui::icon_draw::centered_font(
                    list,
                    icon_code(info.icon.as_deref().unwrap_or("none")).unwrap(),
                    FontKind::Default,
                    [
                        p.x + p.width - 20.0 * self.scale,
                        p.y + p.height - 20.0 * self.scale,
                    ],
                );
            }
            drop(info);
            for (index, line) in lines.iter().enumerate() {
                let x = p.x + p.width / 2.0;
                let y = p.y + p.height - (66.0 + index as f32 * 28.0) * self.scale;
                match line {
                    SelectionLine::Text(label) => {
                        list.color = WHITE;
                        list.text(label, [x, y], self.scale, 0.0, align::CENTER, FontKind::Default);
                    }
                    SelectionLine::Requirement(objective) => {
                        let label = format!("> {}", objective.display(view, content_icons));
                        let width = metrics.width(&label, FontKind::Default, self.scale);
                        let left = x - (width + 27.0 * self.scale) / 2.0;
                        list.color = rgba(0xbfbfbfff);
                        list.text(label, [left, y], self.scale, 0.0, align::LEFT, FontKind::Default);
                        list.color = rgba(0xff341cff);
                        crate::ui::icon_draw::centered(
                            list, icon_code("cancel").unwrap(), [left + width + 15.0 * self.scale, y],
                        );
                        list.color = WHITE;
                    }
                }
            }
            if sector.has_save() && !sector.info.borrow().resources.is_empty() {
                let y = p.y + p.height - (68.0 + lines.len() as f32 * 28.0) * self.scale;
                let label = view.bundle.resolve("@sectors.resources");
                let left = p.x + 26.0 * s + metrics.width(label, FontKind::Default, s);
                list.color = WHITE;
                list.text(
                    label,
                    [p.x + 10.0 * self.scale, y],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let info = sector.info.borrow();
                for (index, key) in info.resources.iter().enumerate() {
                    if let Some(icon) = &view.content(key).ui_icon {
                        let fit = 24.0 * s / icon.width.max(icon.height);
                        list.sprite(
                            &icon.name,
                            left + index as f32 * 27.0 * s,
                            y,
                            icon.width * fit,
                            icon.height * fit,
                            0.0,
                        );
                    }
                }
            }
            if let Some(bounds) = stats {
                self.button(list, bounds, view.bundle.resolve("@stats"), styles, Hit::Stats, atlas);
            }
            if let Some(play) = play {
                let b = play.bounds;
                let over = b.contains(self.pointer[0], self.pointer[1]);
                let disabled = play.hit == Hit::SectorPanel;
                let state = if disabled {
                    "disabled"
                } else if over && self.pressed == Some(play.hit) {
                    "down"
                } else if over {
                    "over"
                } else {
                    "up"
                };
                let style = styles.get("defaultt");
                style.drawable(state).unwrap().draw(list, b, self.scale, 1.0);
                let icon = icon_code(play.icon).unwrap();
                let size = atlas.glyph_min_size(icon, FontKind::Icon);
                let y = b.y + b.height / 2.0;
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list, icon, [b.x + 8.0 * self.scale + size / 2.0, y],
                );
                list.color = style.color(if disabled { "disabledFontColor" } else { "fontColor" }).unwrap();
                list.text(
                    view.bundle.resolve(play.label), [b.x + (b.width + size) / 2.0, y],
                    self.scale, 0.0, align::CENTER, FontKind::Default,
                );
                list.color = WHITE;
            }
            for command in &mut list.commands[panel_start..] {
                command.color.a *= self.panel_alpha;
            }
        } else {
            self.icon_tip = None;
        }
        if let Some(key) = self.stats_sector {
            self.draw_stats(list, key, view, saves, styles, metrics, content_icons, atlas);
        }
        if self.icon_select {
            styles.drawables["black9"].draw(
                list,
                Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
                self.scale,
                1.0,
            );
            let grid = self.icon_grid(view);
            let bounds = Bounds::new(0.0, 80.0 * s, self.viewport[0], self.viewport[1] - 80.0 * s);
            Self::layout_pane(&mut self.popup_pane, bounds, grid.height, s, false, atlas);
            list.push_clip(self.popup_pane.area().rect());
            let [left, top] = self.icon_origin(&grid);
            list.color = Pal::ACCENT;
            for offset in &grid.separators {
                list.rect(left, top - offset - 3.0 * s, grid.width, 3.0 * s);
            }
            let sector = view.sector(self.selected.unwrap());
            let info = sector.info.borrow();
            for (i, (icon, _, _)) in grid.cells.iter().enumerate() {
                let b = self.icon_bounds(&grid, i);
                let checked = match icon {
                    SectorIcon::None => info.icon.is_none() && info.content_icon.is_none(),
                    SectorIcon::Symbol(name) => info.icon.as_deref() == Some(*name),
                    SectorIcon::Content(key) => info.content_icon.as_ref() == Some(key),
                };
                let state = if self.pressed == Some(Hit::IconEntry(i)) {
                    "down"
                } else if checked { "checked" }
                else if b.contains(self.pointer[0], self.pointer[1]) { "over" }
                else { "up" };
                styles.get("squareTogglei").drawable(state).unwrap().draw(list, b, s, 1.0);
                list.color = WHITE;
                match icon {
                    SectorIcon::None | SectorIcon::Symbol(_) => {
                        let name = match icon {
                            SectorIcon::Symbol(name) => *name,
                            _ => "none",
                        };
                        crate::ui::icon_draw::centered(
                            list,
                            icon_code(name).unwrap(),
                            [b.x + b.width / 2.0, b.y + b.height / 2.0],
                        );
                    }
                    SectorIcon::Content(key) => {
                        if let Some(icon) = &view.content(key).ui_icon {
                            list.sprite(
                                &icon.name,
                                b.x + b.width / 2.0,
                                b.y + b.height / 2.0,
                                32.0 * self.scale,
                                32.0 * self.scale,
                                0.0,
                            );
                        }
                    }
                }
            }
            list.pop_clip();
            self.popup_pane.draw_bar(list, styles, s, "defaultPane");
            self.button(
                list,
                self.icon_back(),
                view.bundle.resolve("@back"),
                styles,
                Hit::Back, atlas,
            );
        }
        if self.rework_notice {
            let [width, height] = self.viewport;
            styles.drawables["black9"].draw(list, Bounds::new(0.0, 0.0, width, height), s, 1.0);
            list.color = Pal::ACCENT;
            list.text(view.bundle.resolve("@campaign.rework.title"), [width / 2.0, height - 36.0 * s],
                s, 0.0, align::CENTER, FontKind::Default);
            list.rect(4.0 * s, height - 60.0 * s, width - 8.0 * s, 3.0 * s);
            list.color = WHITE;
            list.text_wrapped(view.bundle.resolve("@campaign.rework.serpulo"), [width / 2.0, height / 2.0],
                (500.0 * s).min(width - 12.0 * s), s, align::CENTER, FontKind::Default);
            self.button(list, self.choice_confirm(), view.bundle.resolve("@ok"), styles, Hit::Acknowledge, atlas);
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
                let b = self.choice_bounds(i, view, metrics);
                self.button(list, b, "", styles, Hit::Choice(id), atlas);
                list.sprite(
                    format!("planets/{}", p.name),
                    b.x + b.width / 2.0,
                    b.y + (b.height - 28.0 * s) / 2.0,
                    b.width - 40.0 * self.scale,
                    b.height - 40.0 * self.scale,
                    0.0,
                );
                list.color = rgba(0xffd37fff);
                list.text(
                    &p.localized_name,
                    [b.x + b.width / 2.0, b.y + b.height - 20.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
            list.color = WHITE;
            list.text_wrapped(
                self.choice_description(view),
                [
                    self.viewport[0] / 2.0,
                    self.choice_bounds(0, view, metrics).y,
                ],
                440.0 * self.scale,
                self.scale,
                align::TOP,
                FontKind::Outline,
            );
            self.button(
                list,
                self.choice_confirm(),
                view.bundle.resolve("@ok"),
                styles,
                Hit::Choose, atlas,
            );
        }
        if self.rename.is_some() || self.confirm_abandon {
            styles.drawables["black9"].draw(
                list,
                Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
                self.scale,
                1.0,
            );
            if self.rename.is_some() {
                let s = self.scale;
                let (cx, cy) = (self.viewport[0] / 2.0, self.viewport[1] / 2.0);
                list.color = rgba(0xffd37fff);
                list.text(view.bundle.resolve("@sectors.rename"), [cx, cy + 104.0 * s],
                    s, 0.0, align::CENTER, FontKind::Default);
                list.rect(cx - 200.0 * s, cy + 78.0 * s, 400.0 * s, 4.0 * s);
                list.color = WHITE;
                list.text(view.bundle.resolve("@name"), [cx, cy + 54.0 * s],
                    s, 0.0, align::CENTER, FontKind::Default);
                let bounds = self.rename_field();
                let (_, field) = self.rename.as_mut().unwrap();
                field.style = TextFieldStyle::from_style(styles.get("defaultField"), atlas, s);
                field.scale = s;
                field.set_bounds(bounds, metrics);
                field.draw(list, metrics, 1.0);
                let empty = field.text_utf16().is_empty();
                for (accept, key, hit) in [(false, "@cancel", Hit::Cancel), (true, "@ok", Hit::AcceptRename)] {
                    let b = self.rename_button(accept);
                    let disabled = accept && empty;
                    let state = if disabled { "disabled" } else if self.pressed == Some(hit) { "down" }
                        else if b.contains(self.pointer[0], self.pointer[1]) { "over" } else { "up" };
                    styles.get("defaultt").drawable(state).unwrap().draw(list, b, s, 1.0);
                    list.color = if disabled { Color::GRAY } else { WHITE };
                    list.text(view.bundle.resolve(key), [b.x + b.width / 2.0, b.y + b.height / 2.0],
                        s, 0.0, align::CENTER, FontKind::Default);
                }
                list.color = WHITE;
                return;
            }
            let popup = self.abandon_popup(view, metrics);
            list.color = WHITE;
            list.nine_patch("window-empty", popup.rect(), s);
            let title_y = popup.y + popup.height - 20.0 * s;
            list.color = Pal::ACCENT;
            list.text(view.bundle.resolve("@confirm"), [self.viewport[0] / 2.0, title_y],
                s, 0.0, align::CENTER, FontKind::Default);
            list.rect(popup.x + 4.0 * s, title_y - 20.0 * s, popup.width - 8.0 * s, 3.0 * s);
            list.color = WHITE;
            list.text_wrapped(
                view.bundle.resolve("@sector.abandon.confirm"),
                [self.viewport[0] / 2.0, self.viewport[1] / 2.0 + 12.0 * s],
                popup.width - 20.0 * s, self.scale,
                align::CENTER,
                FontKind::Default,
            );
            self.button(
                list,
                self.abandon_button(popup, false),
                view.bundle.resolve("@cancel"),
                styles,
                Hit::Cancel, atlas,
            );
            self.button(
                list,
                self.abandon_button(popup, true),
                view.bundle.resolve("@ok"),
                styles,
                Hit::ConfirmAbandon, atlas,
            );
        }
    }
    fn close_stats(&mut self) {
        self.confirm_abandon = false;
        self.stats_sector = None;
        self.stats_tables.clear();
    }

    fn item_tables(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
        content_icons: &dyn ContentIconSource,
    ) -> Vec<StatsTable> {
        let state = &view.logic.state;
        let items = &view.logic.world.items;
        let info = sector.info.borrow();
        let has_base = sector.has_base(state);
        let route = |other: &Sector| {
            format!(
                "{} {}", icon_code("rightOpen").unwrap(), self.name_with_icon(other, view, content_icons)
            )
        };
        let mut tables = Vec::new();
        // displayItems walks the active content list, not saved map keys or derived import rates.
        let rates = |title: &'static str, stats: &SectorStatMap| {
            let stats = stats.borrow();
            let mut entries = Vec::new();
            for item in items {
                let Some(stat) = stats.get(&item.reference()) else { continue };
                let rate = (stat.borrow().mean * 60.0) as i32;
                if rate > 1 {
                    let amount = crate::ui::format::format_amount(rate as i64, view.bundle);
                    entries.push((item.ui_icon.clone().unwrap(),
                        format!("{amount} {}", view.bundle.resolve("@unit.perminute"))));
                }
            }
            (!entries.is_empty()).then(|| StatsTable { title, routes: Vec::new(), entries, columns: 3 })
        };
        if let Some(table) = rates("@sectors.production", &info.production) {
            tables.push(table);
        }
        if let Some(mut table) = rates("@sectors.export", &info.export) {
            if let Some(key) = info.destination {
                let destination = view.sector(key);
                if destination.has_base(state) {
                    table.routes.push(route(&destination));
                }
            }
            tables.push(table);
        }
        if has_base {
            if let Some(mut table) = rates("@sectors.import", &info.imports) {
                let planet = &view.planets.all[sector.planet as usize];
                for source in SectorInfo::import_sources(&sector.info, planet, &view.planets.all, state) {
                    table.routes.push(route(&source));
                }
                tables.push(table);
            }
            // Sector.items uses the rules' default team core in the active sector.
            let stored = super::launch_loadout_dialog::launch_items(view.logic, sector);
            if stored.total > 0 {
                let mut entries = Vec::new();
                stored.each(items, |item, amount| {
                    entries.push((items.resolve(&item).ui_icon.clone().unwrap(),
                        crate::ui::format::format_amount(amount.max(0) as i64, view.bundle)));
                });
                tables.push(StatsTable { title: "@sectors.stored", routes: Vec::new(), entries, columns: 4 });
            }
        }
        tables
    }

    fn stats_layout(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
        saves: &Saves,
        metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
    ) -> StatsLayout {
        let slot = saves.slot(sector.save.unwrap());
        let mut lines = vec![format!(
            "{} [accent]{}",
            view.bundle.resolve("@sectors.time"),
            slot.play_time(
                saves.get_current().map(|slot| slot.id),
                saves.get_total_playtime()
            )
        )];
        let description = sector.preset
            .map(|id| &view.presets.all[id as usize])
            .filter(|preset| preset.description.is_some())
            .and_then(|preset| preset.display_description(|name| {
                view.bundle.format("mod.display", &[name])
            }));
        let has_description = description.is_some();
        if let Some(description) = description {
            lines.insert(0, description);
        }
        let info = sector.info.borrow();
        if info.attempts > 0 {
            lines.push(format!(
                "{} [accent]{}",
                view.bundle.resolve("@sectors.attempts"),
                info.attempts
            ));
        }
        let has_base = sector.has_base(&view.logic.state);
        if info.waves && has_base {
            lines.push(format!(
                "{} [accent]{}",
                view.bundle.resolve("@sectors.wave"),
                info.wave
            ));
        }
        if sector.is_attacked(&view.logic.state, view.logic.network_client) || !has_base {
            lines.push(Self::threat_label(sector, view));
        }
        let resource_heading = if sector.has_save() && !info.resources.is_empty() {
            let index = lines.len();
            lines.push(view.bundle.resolve("@sectors.resources").into());
            Some(index)
        } else {
            None
        };
        let lockdown = sector.is_frozen(&view.logic.state, view.logic.network_client)
            .then(|| {
                lines.push(crate::ui::format::format_icons(
                    view.bundle.resolve("@sector.lockdown"),
                    content_icons,
                ));
                lines.len() - 1
            });
        drop(info);
        // Use the same label widths, font and scale for wheel limits and drawing.
        let p = self.popup();
        let mut top = 16.0 * self.scale;
        let mut rows = Vec::new();
        for (index, text) in lines.into_iter().enumerate() {
            let width = if index == 0 && has_description {
                420.0 * self.scale
            } else {
                p.width - 20.0 * self.scale
            };
            let height = metrics.wrapped_height(&text, FontKind::Default, self.scale, width);
            rows.push(StatsRow::Text { top, inset: 10.0 * self.scale, width, text });
            let padding = if lockdown == Some(index) { 10.0 } else { 5.0 };
            top += height + padding * self.scale;
            if resource_heading == Some(index) {
                rows.push(StatsRow::Resources { top });
                top += (24.0 + 5.0) * self.scale;
            }
        }
        let s = self.scale;
        for (table, section) in self.stats_tables.iter().enumerate() {
            let title = view.bundle.resolve(section.title);
            for (line, text) in std::iter::once(title).chain(section.routes.iter().map(String::as_str)).enumerate() {
                let inset = if line == 0 { 10.0 * s } else { 20.0 * s };
                let width = p.width - inset - 10.0 * s;
                rows.push(StatsRow::Text { top, inset, width, text: text.to_owned() });
                top += metrics.wrapped_height(text, FontKind::Default, s, width) + 5.0 * s;
            }
            // Arc's inner table gives each icon/label pair shared column widths.
            let mut widths = vec![(0.0_f32, 0.0_f32); section.columns];
            let gap = if section.columns == 3 { 3.0 * s } else { 0.0 };
            for (i, (icon, label)) in section.entries.iter().enumerate() {
                let (image, text) = &mut widths[i % section.columns];
                *image = (*image).max(icon.width * s + 3.0 * s);
                *text = (*text).max(metrics.width(label, FontKind::Default, s) + gap);
            }
            let width: f32 = widths.iter().map(|(image, text)| image + text).sum();
            let fit = ((p.width - 30.0 * s) / width).min(1.0);
            let scale = s * fit;
            for (r, row) in section.entries.chunks(section.columns).enumerate() {
                let height = row.iter().map(|(icon, _)| icon.height * scale)
                    .fold(metrics.line_height(FontKind::Default, scale), f32::max);
                let mut left = 20.0 * s;
                for col in 0..row.len() {
                    let (image, text) = widths[col];
                    let x = left + (image * fit - 3.0 * scale) / 2.0;
                    let label_x = left + image * fit;
                    rows.push(StatsRow::Item {
                        table, index: r * section.columns + col, x, label_x,
                        center: top + height / 2.0, scale,
                    });
                    left = label_x + text * fit;
                }
                top += height;
            }
            top += 5.0 * s;
        }
        StatsLayout { rows, height: top }
    }

    fn draw_stats(
        &mut self,
        list: &mut DrawList,
        key: SectorId,
        view: &CampaignView<'_>,
        saves: &Saves,
        styles: &Styles,
        metrics: &impl TextMetrics,
        content_icons: &dyn ContentIconSource,
        atlas: &impl MenuAssetSource,
    ) {
        let sector = &*view.sector(key);
        let p = self.popup();
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
        list.color = WHITE;
        list.text(
            self.name(key, view),
            [self.viewport[0] / 2.0, self.viewport[1] - 36.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let layout = self.stats_layout(sector, view, saves, metrics, content_icons);
        Self::layout_pane(&mut self.popup_pane, p, layout.height, self.scale, false, atlas);
        let widget = self.popup_pane.widget();
        let origin = widget.y + widget.height;
        list.push_clip(self.popup_pane.area().rect());
        for row in layout.rows {
            list.color = WHITE;
            match row {
                StatsRow::Text { top, inset, width, text } => list.text_wrapped(
                    text,
                    [p.x + inset, origin - top],
                    width,
                    self.scale,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                ),
                StatsRow::Item { table, index, x, label_x, center, scale } => {
                    let (icon, label) = &self.stats_tables[table].entries[index];
                    let y = origin - center;
                    list.sprite(&icon.name, p.x + x, y, icon.width * scale, icon.height * scale, 0.0);
                    list.color = Color::LIGHT_GRAY;
                    list.text(label, [p.x + label_x, y], scale, 0.0, align::LEFT, FontKind::Default);
                }
                StatsRow::Resources { top } => {
                    let size = 24.0 * self.scale;
                    let mut x = p.x + 20.0 * self.scale + size / 2.0;
                    let info = sector.info.borrow();
                    for resource in &info.resources {
                        if let Some(icon) = &view.content(resource).ui_icon {
                            let fit = (size / icon.width).min(size / icon.height);
                            list.sprite(
                                &icon.name, x, origin - top - size / 2.0,
                                icon.width * fit, icon.height * fit, 0.0,
                            );
                            x += size + 3.0 * self.scale;
                        }
                    }
                }
            }
        }
        list.pop_clip();
        self.popup_pane.draw_bar(list, styles, self.scale, "defaultPane");
        list.color = WHITE;
        self.button(
            list,
            self.popup_button(false),
            view.bundle.resolve("@back"),
            styles,
            Hit::Back, atlas,
        );
        self.button(
            list,
            self.popup_button(true),
            view.bundle.resolve("@sector.abandon"),
            styles,
            Hit::Abandon, atlas,
        );
    }
}
