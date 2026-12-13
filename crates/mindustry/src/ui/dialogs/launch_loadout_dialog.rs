// Source: core/src/mindustry/ui/dialogs/LaunchLoadoutDialog.java
use super::{
    loadout_dialog::{LoadoutAction, LoadoutDialog},
    research_dialog::CampaignView,
    schematic_preview::SchematicImage,
};
use crate::{
    arc::{
        math::Mathf,
        scene::ui::scroll_pane::{DrawableMetrics, ScrollPane},
        settings::{SettingValue, Settings},
    },
    content::{ContentRegistry, Loadouts},
    core::Logic,
    ctype::ContentRef,
    game::{Schematic, SchematicHandle, SchematicsLibrary, Universe},
    graphics::{
        draw::{DrawList, FontKind, align},
        schematic_renderer::SchematicRenderer,
    },
    type_::{ItemSeq, ItemStackSeqRef, Sector, SectorId},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::{PaneGesture, pane_bounds},
    },
    world::BuildingRef,
};
use std::{io, rc::Rc, time::Instant};

/// Sector.items and Sector.addItems use the current sector's rules.defaultTeam core.
pub fn launch_core<'a>(logic: &'a Logic, sector: &Sector) -> Option<&'a BuildingRef> {
    if !sector.is_being_played(&logic.state, logic.network_client) {
        return None;
    }
    logic.state.teams.player_cores(&logic.state.rules.borrow()).first()
}

pub(super) fn launch_items(logic: &Logic, sector: &Sector) -> ItemSeq {
    let storage = launch_core(logic, sector).and_then(|core| {
        logic.world.resolve_building_ref(&logic.units, core, None).items.as_ref()
    });
    sector.items(&logic.state, logic.network_client, &logic.world.items, storage)
}

pub struct LaunchLoadoutServices<'a> {
    pub universe: &'a mut Universe,
    pub settings: &'a mut Settings,
    pub registry: &'a ContentRegistry,
    pub schematics: &'a SchematicsLibrary,
    pub loadouts: &'a Loadouts,
}
#[derive(Clone, Debug, PartialEq)]
pub enum LaunchLoadoutCommand {
    Closed,
    InvalidAmount(i32),
    /// Selected schematic and launch resources are already persisted in the one Universe.
    Launch {
        from: SectorId,
        to: SectorId,
        core: ContentRef,
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Max,
    Resources,
    Launch,
    Schematic(usize),
}

const FOOTER: [(Hit, &str, &str); 4] = [
    (Hit::Back, "@back", "left"),
    (Hit::Max, "@resources.max", "add"),
    (Hit::Resources, "@resources", "edit"),
    (Hit::Launch, "@launch.text", "ok"),
];

#[derive(Default)]
pub(super) struct CampaignPane {
    pub(super) bounds: Bounds,
    pub(super) scroll: ScrollPane,
    gesture: Option<PaneGesture>,
}

impl CampaignPane {
    pub(super) fn layout(&mut self, bounds: Bounds, pref: [f32; 2]) {
        self.bounds = bounds;
        self.scroll.layout(bounds.width, bounds.height, pref);
        self.scroll.prepare_draw();
    }
    pub(super) fn area(&self) -> Bounds {
        pane_bounds(self.bounds, self.scroll.widget_area)
    }
    fn bar_width(&self) -> f32 {
        let style = &self.scroll.style;
        style.v_scroll.iter().chain(&style.v_knob)
            .map(|d| d.min_width).fold(0.0, f32::max)
    }
    pub(super) fn widget(&self) -> Bounds {
        let [dx, dy] = self.scroll.widget_position();
        let [w, h] = self.scroll.widget_size;
        Bounds::new(self.bounds.x + dx, self.bounds.y + dy, w, h)
    }
    pub(super) fn pointer_down(&mut self, point: [f32; 2]) -> bool {
        if self.scroll.pointer_down(point[0] - self.bounds.x, point[1] - self.bounds.y, 0, true) {
            return true;
        }
        self.scroll.gesture_touch_down();
        self.gesture = Some(PaneGesture::new(0, point, 0, Instant::now()));
        false
    }
    pub(super) fn pointer_moved(&mut self, point: [f32; 2]) -> bool {
        if self.scroll.pointer_dragged(point[0] - self.bounds.x, point[1] - self.bounds.y, 0) {
            return true;
        }
        if let Some(gesture) = &mut self.gesture {
            if let Some([dx, dy]) = gesture.dragged(point, 0, Instant::now(), self.scroll.half_tap_square_size) {
                self.scroll.panning = true;
                return self.scroll.pan(dx, dy);
            }
        }
        false
    }
    pub(super) fn pointer_up(&mut self, point: [f32; 2]) -> bool {
        self.scroll.pointer_up(0);
        self.gesture.take().is_some_and(|mut gesture| {
            gesture.up(point, 0, Instant::now(), &mut self.scroll)
        })
    }
    pub(super) fn draw_bar(&self, list: &mut DrawList, styles: &Styles, scale: f32, style: &str) {
        if self.scroll.scroll[1] {
            for (key, rect) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                styles.get(style).drawable(key).unwrap().draw(
                    list, pane_bounds(self.bounds, rect), scale, self.scroll.draw_alpha(),
                );
            }
        }
    }
}

struct LaunchLayout {
    title: [f32; 2],
    divider: Bounds,
    source: [f32; 2],
    capacity: [f32; 2],
    missing: [f32; 2],
    item_widths: [f32; 4],
    item_height: f32,
}

pub struct LaunchLoadoutDialog {
    pub shown: bool,
    pub mobile: bool,
    pub loadout: LoadoutDialog,
    pub total: ItemSeq,
    pub selected: Option<SchematicHandle>,
    pub valid: bool,
    pub last_capacity: i32,
    pub from: Option<SectorId>,
    pub destination: Option<SectorId>,
    pub core: Option<ContentRef>,
    choices: Vec<SchematicHandle>,
    checked: Option<usize>,
    available: ItemSeq,
    resources: ItemSeq,
    schematic_items: ItemSeq,
    forced_resources: Option<ItemSeq>,
    editing: ItemStackSeqRef,
    editing_available: ItemSeq,
    viewport: [f32; 2],
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    columns: usize,
    rows: bool,
    window_padding: [f32; 4],
    button_padding: [f32; 4],
    footer_icon_sizes: [f32; 4],
    main: CampaignPane,
    requirements: CampaignPane,
    requirements_focused: bool,
    cells: Vec<(ContentRef, String)>,
}
impl Default for LaunchLoadoutDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            loadout: Default::default(),
            total: ItemSeq::new(0),
            selected: None,
            valid: false,
            last_capacity: 0,
            from: None,
            destination: None,
            core: None,
            choices: Vec::new(),
            checked: None,
            available: ItemSeq::new(0),
            resources: ItemSeq::new(0),
            schematic_items: ItemSeq::new(0),
            forced_resources: None,
            editing: ItemStackSeqRef::new(),
            editing_available: ItemSeq::new(0),
            viewport: [0.0; 2],
            scale: 1.0,
            pointer: [0.0; 2],
            pressed: None,
            columns: 1,
            rows: false,
            window_padding: [0.0; 4],
            button_padding: [0.0; 4],
            footer_icon_sizes: [0.0; 4],
            main: CampaignPane::default(),
            requirements: CampaignPane::default(),
            requirements_focused: false,
            cells: Vec::new(),
        }
    }
}
impl LaunchLoadoutDialog {
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl crate::ui::menu_builder::MenuAssetSource) {
        self.loadout.set_text_styles(styles, assets);
        self.window_padding = assets.drawable_padding("window-empty");
        // Styles.togglet uses the same nine-patch margins in every state.
        self.button_padding = assets.drawable_padding("button");
        self.footer_icon_sizes = FOOTER.map(|(_, _, icon)| {
            assets.glyph_min_size(icon_code(icon).unwrap(), FontKind::Icon)
        });
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * self.scale,
                min_height: region.height * self.scale,
                ..Default::default()
            }
        };
        self.main.scroll.style.v_scroll = Some(metric("scroll"));
        self.main.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        self.requirements.scroll.style = self.main.scroll.style;
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if self.shown { self.loadout.focused_text_field_id() } else { None }
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.loadout.cancel_native_repeat(field_id);
    }
    pub fn take_text_commands(&mut self) -> Vec<crate::arc::scene::ui::text_field::TextFieldCommand> {
        self.loadout.take_text_commands()
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
        self.loadout.resize(width, height, scale);
    }
    pub(super) fn act(&mut self, delta_seconds: f32) {
        self.main.scroll.act(delta_seconds);
        self.requirements.scroll.act(delta_seconds);
    }
    fn allow_resources(&self, view: &CampaignView<'_>) -> bool {
        let sector = &*view.sector(self.destination.unwrap());
        sector.allow_launch_loadout(
            &view.planets.all[sector.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        )
    }
    fn allow_schematics(&self, view: &CampaignView<'_>) -> bool {
        let sector = &*view.sector(self.destination.unwrap());
        sector.allow_launch_schematics(
            &view.planets.all[sector.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        )
    }
    pub fn show(
        &mut self,
        core: ContentRef,
        from: SectorId,
        to: SectorId,
        view: &CampaignView<'_>,
        services: &mut LaunchLoadoutServices<'_>,
        forced_resources: Option<&ItemSeq>,
    ) -> io::Result<()> {
        self.from = Some(from);
        self.destination = Some(to);
        self.core = Some(core.clone());
        // The button rows and schematic table are built once per show().
        self.rows = self.mobile && self.viewport[1] > self.viewport[0];
        self.columns = ((self.viewport[0] / (230.0 * self.scale)) as usize).max(1);
        for pane in [&mut self.main, &mut self.requirements] {
            pane.scroll = ScrollPane::new(pane.scroll.style);
            pane.gesture = None;
        }
        let schematics = self.allow_schematics(view);
        self.main.scroll.disable[0] = schematics;
        // Dialog.updateScrollFocus selects the first pane in the content table.
        self.requirements_focused = !schematics && self.description(view).is_none();
        self.pressed = None;
        self.loadout.shown = false;
        let source = &*view.sector(from);
        let planet = &view.planets.all[from.planet as usize];
        self.available = launch_items(view.logic, source);
        let mut resources = services
            .universe
            .get_launch_resources(services.settings, &view.logic.world.items)
            .map_err(io::Error::other)?
            .copy();
        if planet.allow_launch_loadout {
            for item in &view.logic.world.items {
                if !item.is_on_planet(Some(planet.id()), crate::content::Planets::SUN) {
                    resources.set(item.id(), 0);
                }
            }
            services.universe.update_launch_resources(
                resources,
                services.settings,
                &view.logic.world.items,
            )?;
        }
        let block = view.logic.world.resolve_block(&core);
        self.selected = Some(
            services
                .universe
                .get_loadout(
                    &block.name,
                    services.settings,
                    services.schematics.loadouts().get(&core).map(Vec::as_slice),
                    Rc::clone(&services.loadouts.basic_shard),
                )
                .unwrap_or_else(|| {
                    Rc::clone(
                        &services.schematics.loadouts()
                            .get(&view.logic.world.block_ref(crate::content::Blocks::CORE_SHARD))
                            .unwrap()[0],
                    )
                }),
        );
        self.choices.clear();
        if schematics {
            let loadouts = services.schematics.loadouts();
            for (candidate, group) in loadouts.iter() {
                if view.logic.world.resolve_block(candidate).size > block.size {
                    continue;
                }
                for schematic in group.unwrap() {
                    if schematic.borrow().tiles.borrow().iter().all(|tile| {
                        let tile = tile.borrow();
                        let block = view.logic.world.resolve_block(&tile.block);
                        block.supports_env(planet.default_env)
                            && block.is_on_planet(Some(planet.id()), crate::content::Planets::SUN)
                    }) {
                        self.choices.push(Rc::clone(schematic));
                    }
                }
            }
        }
        // ButtonGroup checks its first child even if the saved loadout was
        // filtered out. Only a click changes the selected schematic itself.
        self.checked = self.choices.iter()
            .rposition(|choice| Rc::ptr_eq(choice, self.selected.as_ref().unwrap()))
            .or_else(|| (!self.choices.is_empty()).then_some(0));
        self.forced_resources = forced_resources.cloned();
        self.update(view, services)?;
        self.shown = true;
        Ok(())
    }
    pub fn update(
        &mut self,
        view: &CampaignView<'_>,
        services: &mut LaunchLoadoutServices<'_>,
    ) -> io::Result<()> {
        let selected = self.selected.as_ref().unwrap().borrow();
        let core = selected
            .find_core(|reference| SchematicsLibrary::is_loadout_core(&view.logic.world, reference))
            .map_err(io::Error::other)?;
        self.last_capacity =
            (view.planets.all[self.from.unwrap().planet as usize].launch_capacity_multiplier
                * view.logic.world.resolve_block(&core).item_capacity as f32) as i32;
        self.schematic_items =
            selected.requirements(&view.logic.world.blocks, &view.logic.world.items);
        drop(selected);
        let mut resources = services
            .universe
            .get_launch_resources(services.settings, &view.logic.world.items)
            .map_err(io::Error::other)?
            .copy();
        resources.min(self.last_capacity, &view.logic.world.items);
        if !self.allow_resources(view) {
            resources.clear();
            if view.sector(self.destination.unwrap()).preset.is_some() {
                resources.add_seq(
                    self.forced_resources
                        .as_ref()
                        .expect("Preset launch resources are prepared from its real map rules"),
                    &view.logic.world.items,
                );
            }
        } else if services.settings.get_bool_or("maxresources", true) {
            for item in &view.logic.world.items {
                resources.set(
                    item.id(),
                    Mathf::clamp_int(
                        self.available.get(item.id()).wrapping_sub(self.schematic_items.get(item.id())),
                        0,
                        self.last_capacity,
                    ),
                );
            }
        }
        self.resources = resources.copy();
        services.universe.update_launch_resources(
            resources,
            services.settings,
            &view.logic.world.items,
        )?;
        self.total = self.schematic_items.copy();
        self.total.add_seq(&self.resources, &view.logic.world.items);
        self.valid = self.available.has_seq(&self.total);
        self.rebuild_items(view);
        Ok(())
    }
    pub fn launch_completed(&mut self) {
        self.shown = false;
    }
    fn description<'a>(&self, view: &'a CampaignView<'_>) -> Option<&'a str> {
        let id = view.sector(self.destination.unwrap()).preset?;
        view.presets.all[id as usize].description.as_deref()
    }
    fn layout(&mut self, view: &CampaignView<'_>, metrics: &impl TextMetrics) -> LaunchLayout {
        let s = self.scale;
        let [w, h] = self.viewport;
        let [left, right, top, bottom] = self.window_padding.map(|v| v * s);
        let center = (w + left - right) / 2.0;
        let line = metrics.line_height(FontKind::Default, s);
        let title = [center, h - top - line / 2.0];
        let divider = Bounds::new(
            left + 4.0 * s, h - top - line - 7.0 * s, w - left - right - 8.0 * s, 3.0 * s,
        );
        // Dialog pads cont and buttons by 3 on each side. The invisible
        // missing-resources label continues to occupy its row.
        let content_top = divider.y - 7.0 * s;
        let buttons_height = if self.rows { 140.0 } else { 70.0 };
        let content_bottom = bottom + (buttons_height + 9.0) * s;
        let content_width = w - left - right - 6.0 * s;
        let schematics = self.allow_schematics(view);
        let description = if schematics { None } else { self.description(view) };
        let main_pad = if schematics {
            3.0 * s
        } else if description.is_some() {
            10.0 * s
        } else {
            0.0
        };
        let label_row = line + 6.0 * s;
        let labels = if schematics { 3.0 } else { 2.0 };
        let fixed = label_row * labels + 2.0 * main_pad + 6.0 * s;
        let space = (content_top - content_bottom - fixed).max(0.0);

        let mut item_widths = [0.0_f32; 4];
        for (index, (_, text)) in self.cells.iter().enumerate() {
            let width = (24.0 + 2.0 + 4.0) * s + metrics.width(text, FontKind::Default, s);
            item_widths[index % 4] = item_widths[index % 4].max(width);
        }
        let item_height = (24.0 * s).max(line);
        let items_width = item_widths.iter().sum::<f32>();
        let items_height = self.cells.len().div_ceil(4) as f32 * item_height;
        let main_width = (content_width - 2.0 * main_pad).round();
        let main_pref = if schematics {
            let pitch = 208.0 * s;
            [
                self.columns.min(self.choices.len()) as f32 * pitch,
                self.choices.len().div_ceil(self.columns) as f32 * pitch,
            ]
        } else if let Some(text) = description {
            let mut width = main_width;
            let mut height = metrics.wrapped_height(text, FontKind::Default, s, width);
            if height + items_height > space {
                width -= self.main.bar_width();
                height = metrics.wrapped_height(text, FontKind::Default, s, width);
            }
            [width, height]
        } else {
            [0.0; 2]
        };

        // Both ScrollPanes have minHeight 0. Table weights the available
        // height by their preferred heights. Only a description uses growY.
        let preferred = main_pref[1] + items_height;
        let ratio = if preferred > space { space / preferred } else { 1.0 };
        let items_h = items_height * ratio;
        let main_h = if description.is_some() { space - items_h } else { main_pref[1] * ratio };
        let mut y = content_top - (space - main_h - items_h) / 2.0;
        let source = [center, y - label_row / 2.0];
        y -= label_row + main_pad;
        self.main.layout(
            Bounds::new(
                (center - main_width / 2.0).round(), y.round() - main_h.round(),
                main_width, main_h.round(),
            ),
            main_pref,
        );
        y -= main_h + main_pad;
        let capacity = [center, y - label_row / 2.0];
        if schematics {
            y -= label_row;
        }
        let bar = if items_h.round() < items_height { self.requirements.bar_width() } else { 0.0 };
        let items_w = (items_width + bar).min(content_width - 6.0 * s);
        self.requirements.layout(
            Bounds::new(
                (center - items_w / 2.0).round(), (y - 3.0 * s).round() - items_h.round(),
                items_w.round(), items_h.round(),
            ),
            [items_width, items_height],
        );
        let missing = [center, y - items_h - 6.0 * s - label_row / 2.0];
        LaunchLayout { title, divider, source, capacity, missing, item_widths, item_height }
    }
    fn card(&self, index: usize) -> Bounds {
        let p = self.main.widget();
        let columns = self.columns;
        // Arc Table centers the occupied columns and rows. Each button has
        // four units of padding on all sides, including the two outside edges.
        let pitch = 208.0 * self.scale;
        let width = columns.min(self.choices.len()) as f32 * pitch;
        let height = self.choices.len().div_ceil(columns) as f32 * pitch;
        let left = (p.width - width) / 2.0;
        let top = (p.height - height) / 2.0;
        let size = (200.0 * self.scale).round();
        Bounds::new(
            p.x + (left + (index % columns) as f32 * pitch + 4.0 * self.scale).round(),
            p.y + p.height
                - (top + (index / columns) as f32 * pitch + 4.0 * self.scale).round() - size,
            size,
            size,
        )
    }
    fn preview_bounds(&self, card: Bounds, schematic: &Schematic) -> Bounds {
        // b.add(new SchematicImage(s)) is an unfilled cell. Arc caps each
        // dimension at the drawable preference before Image applies Scaling.fit.
        let [left, right, top, bottom] = self.button_padding.map(|v| v * self.scale);
        let [pref_w, pref_h] = SchematicRenderer::size(schematic);
        let inner_w = card.width - left - right;
        let inner_h = card.height - top - bottom;
        let width = inner_w.min(pref_w as f32 * self.scale);
        let height = inner_h.min(pref_h as f32 * self.scale);
        Bounds::new(
            card.x + (left + (inner_w - width) / 2.0).round(),
            card.y + card.height - (top + (inner_h - height) / 2.0).round() - height.round(),
            width.round(),
            height.round(),
        )
    }
    fn footer(&self, hit: Hit, allow_resources: bool) -> Bounds {
        let s = self.scale;
        let [left, right, _, bottom] = self.window_padding.map(|v| v * s);
        let center = (self.viewport[0] + left - right) / 2.0;
        let count = if allow_resources { 4 } else { 2 };
        let index = match hit {
            Hit::Back => 0,
            Hit::Max => 1,
            Hit::Resources => 2,
            Hit::Launch => count - 1,
            _ => unreachable!(),
        };
        // In portrait the launch button spans the first two columns.
        let pitch = 160.0 + 6.0;
        let launch_width = 160.0 + 160.0 + 4.0;
        let (x, y, width) = if !self.rows {
            ((index as f32 - count as f32 / 2.0) * pitch + 3.0, 6.0, 160.0)
        } else if hit == Hit::Launch {
            let offset = if allow_resources { -pitch / 2.0 } else { 0.0 };
            (offset - launch_width / 2.0, 6.0, launch_width)
        } else if allow_resources {
            ((index as f32 - 1.5) * pitch + 3.0, 76.0, 160.0)
        } else {
            // Only the spanning cell occupies column two. Table splits its
            // excess in computeSize, then distributes that column in layout.
            let extra = (launch_width + 6.0 - pitch) / 2.0;
            let second = (extra - 6.0) / 2.0;
            (-(160.0 + second) / 2.0, 76.0, 160.0)
        };
        Bounds::new(
            (center + x * s).round(), (bottom + y * s).round(),
            (width * s).round(), (64.0 * s).round(),
        )
    }
    fn footer_enabled(&self, hit: Hit, settings: &Settings) -> bool {
        match hit {
            Hit::Launch => self.valid,
            Hit::Resources => !settings.get_bool_or("maxresources", true),
            _ => true,
        }
    }
    fn hit(&self, view: &CampaignView<'_>, settings: &Settings) -> Option<Hit> {
        let [x, y] = self.pointer;
        let allow = self.allow_resources(view);
        for (hit, _, _) in FOOTER {
            if !allow && matches!(hit, Hit::Max | Hit::Resources) {
                continue;
            }
            if self.footer_enabled(hit, settings) && self.footer(hit, allow).contains(x, y) {
                return Some(hit);
            }
        }
        if self.allow_schematics(view) && self.main.area().contains(x, y) {
            return self
                .choices
                .iter()
                .enumerate()
                .find(|(i, _)| self.card(*i).contains(x, y))
                .map(|(i, _)| Hit::Schematic(i));
        }
        None
    }
    pub fn input(
        &mut self,
        event: UiInput,
        view: &CampaignView<'_>,
        services: &mut LaunchLoadoutServices<'_>,
        metrics: &impl TextMetrics,
    ) -> io::Result<Option<LaunchLoadoutCommand>> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.pointer = [*x, *y];
        }
        if self.loadout.shown {
            let action =
                self.loadout
                    .input(event, &mut self.editing, Some(&self.editing_available), &view.logic.world.items, metrics);
            match action {
                Some(LoadoutAction::Hidden) => {
                    services.universe.update_launch_resources(
                        ItemSeq::from_stack_seq(view.logic.world.item_count, &self.editing, |item| view.logic.world.items.resolve(item).id()),
                        services.settings,
                        &view.logic.world.items,
                    )?;
                    self.update(view, services)?;
                }
                Some(LoadoutAction::Reset) => {
                    self.editing.clear();
                    let planet = self.from.unwrap().planet;
                    self.loadout
                        .reseed(&self.editing, &view.logic.world.items, |item| {
                            view.unlocked(&item.content_value())
                                && item.is_on_planet(Some(planet), crate::content::Planets::SUN)
                        });
                }
                Some(LoadoutAction::InvalidAmount(amount)) => {
                    return Ok(Some(LaunchLoadoutCommand::InvalidAmount(amount)));
                }
                _ => {}
            }
            return Ok(None);
        }
        self.layout(view, metrics);
        if matches!(&event, UiInput::PointerMoved { .. } | UiInput::PointerDown) {
            let [x, y] = self.pointer;
            if self.main.bounds.contains(x, y) {
                self.requirements_focused = false;
            } else if self.requirements.bounds.contains(x, y) {
                self.requirements_focused = true;
            }
        }
        match event {
            UiInput::PointerMoved { .. } => {
                for pane in [&mut self.main, &mut self.requirements] {
                    if pane.pointer_moved(self.pointer) {
                        self.pressed = None;
                    }
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(view, services.settings);
                for pane in [&mut self.main, &mut self.requirements] {
                    if pane.bounds.contains(self.pointer[0], self.pointer[1]) && pane.pointer_down(self.pointer) {
                        self.pressed = None;
                    }
                }
            }
            UiInput::PointerUp => {
                for pane in [&mut self.main, &mut self.requirements] {
                    if pane.pointer_up(self.pointer) {
                        self.pressed = None;
                    }
                }
                let hit = self.hit(view, services.settings);
                if self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Back) => {
                            self.shown = false;
                            return Ok(Some(LaunchLoadoutCommand::Closed));
                        }
                        Some(Hit::Max) => {
                            let max = !services.settings.get_bool_or("maxresources", true);
                            services
                                .settings
                                .put("maxresources", SettingValue::Bool(max));
                            self.update(view, services)?;
                        }
                        Some(Hit::Resources) => {
                            // The parent holds the sector inventory from show(). The editor
                            // reads the launch resources and schematic cost when opened.
                            let world = &view.logic.world;
                            self.editing = services.universe
                                .get_launch_resources(services.settings, &world.items)
                                .map_err(io::Error::other)?
                                .to_seq(|id| world.items.current_ref(id));
                            let cost = self.selected.as_ref().unwrap().borrow()
                                .requirements(&world.blocks, &world.items);
                            self.editing_available = self.available.copy();
                            cost.each(&world.items, |item, amount| {
                                self.editing_available.remove(world.items.resolve(&item).id(), amount);
                            });
                            let planet = self.from.unwrap().planet;
                            self.loadout.mobile = self.mobile;
                            self.loadout.show(
                                self.last_capacity,
                                &self.editing,
                                &view.logic.world.items,
                                |item| {
                                    view.unlocked(&item.content_value())
                                        && item.is_on_planet(
                                            Some(planet),
                                            crate::content::Planets::SUN,
                                        )
                                },
                            );
                        }
                        Some(Hit::Schematic(index)) => {
                            self.checked = Some(index);
                            self.selected = Some(Rc::clone(&self.choices[index]));
                            self.update(view, services)?;
                        }
                        Some(Hit::Launch) => {
                            let core = self.core.as_ref().unwrap().clone();
                            services.universe.update_loadout(
                                &view.logic.world.resolve_block(&core).name,
                                Rc::clone(self.selected.as_ref().unwrap()),
                                services.settings,
                            );
                            return Ok(Some(LaunchLoadoutCommand::Launch {
                                from: self.from.unwrap(),
                                to: self.destination.unwrap(),
                                core,
                            }));
                        }
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                self.shown = false;
                return Ok(Some(LaunchLoadoutCommand::Closed));
            }
            UiInput::Scroll { amount } => {
                let pane = if self.requirements_focused { &mut self.requirements } else { &mut self.main };
                pane.scroll.wheel(0.0, amount);
            }
            _ => {}
        }
        Ok(None)
    }
    fn rebuild_items(&mut self, view: &CampaignView<'_>) {
        let allow = self.allow_resources(view);
        self.cells.clear();
        let items = &view.logic.world.items;
        self.total.each(items, |reference, amount| {
            let item = items.resolve(&reference);
            let id = item.id();
            let schematic = self.schematic_items.get(id);
            let launch = self.resources.get(id);
            let sum = launch.wrapping_add(schematic);
            if sum == 0 {
                return;
            }
            let total = if allow {
                format!("{sum}[gray] ({launch} + {schematic})")
            } else {
                sum.to_string()
            };
            let text = if self.available.has_amount(id, amount) {
                total
            } else {
                format!("[scarlet]{}[lightgray]/{total}", self.available.get(id).min(amount))
            };
            self.cells.push((reference, text));
        });
    }
    fn draw_requirements(
        &self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        styles: &Styles,
        layout: &LaunchLayout,
    ) {
        let s = self.scale;
        let icon_size = 24.0 * s;
        let row_height = layout.item_height;
        let widths = layout.item_widths;
        let width = widths.iter().sum::<f32>();
        let height = self.cells.len().div_ceil(4) as f32 * row_height;
        let widget = self.requirements.widget();
        let left = widget.x + (widget.width - width) / 2.0;
        let top = widget.y + (widget.height + height) / 2.0;
        list.push_clip(self.requirements.area().rect());
        for (index, (reference, text)) in self.cells.iter().enumerate() {
            let x = left + widths[..(index % 4)].iter().sum::<f32>();
            let y = top - (index / 4) as f32 * row_height - row_height / 2.0;
            let icon = view.logic.world.items.resolve(reference).ui_icon.as_ref().unwrap();
            list.color = WHITE;
            list.sprite(&icon.name, x + icon_size / 2.0, y, icon_size, icon_size, 0.0);
            list.text(
                text.as_str(),
                [x + icon_size + 2.0 * s, y],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.requirements.draw_bar(list, styles, s, "defaultPane");
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        settings: &Settings,
        styles: &Styles,
        metrics: &impl TextMetrics,
        render_preview: &mut impl FnMut(&Schematic, &mut DrawList, Bounds),
    ) {
        if !self.shown {
            return;
        }
        let layout = self.layout(view, metrics);
        let dialog = styles.get("defaultDialog");
        let bounds = Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]);
        dialog.drawable("stageBackground").unwrap().draw(list, bounds, self.scale, 1.0);
        dialog.drawable("background").unwrap().draw(list, bounds, self.scale, 1.0);
        list.color = dialog.color("titleFontColor").unwrap();
        list.text(
            view.bundle.resolve("@configure"),
            layout.title,
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let [x, y, width, height] = layout.divider.rect();
        list.rect(x, y, width, height);
        list.color = WHITE;
        let source = &*view.sector(self.from.unwrap());
        let name = source.name(
            &view.planets.all[source.planet as usize],
            source.preset.map(|id| &view.presets.all[id as usize]),
        );
        list.text(
            view.bundle.format("launch.from", &[&name]),
            layout.source,
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        if self.allow_schematics(view) {
            let area = self.main.area();
            list.push_clip(area.rect());
            for (index, schematic) in self.choices.iter().enumerate() {
                let b = self.card(index);
                let [x, y] = self.pointer;
                let over = !self.loadout.shown && area.contains(x, y) && b.contains(x, y);
                let state = if over && self.pressed == Some(Hit::Schematic(index)) {
                    "down"
                } else if self.checked == Some(index) {
                    "checked"
                } else if over {
                    "over"
                } else {
                    "up"
                };
                styles.get("togglet").drawable(state).unwrap().draw(list, b, self.scale, 1.0);
                let schematic = schematic.borrow();
                SchematicImage::default().draw(
                    list,
                    &schematic,
                    self.preview_bounds(b, &schematic),
                    self.scale,
                    // SchematicImage checks its grandparent, here the pane table.
                    false,
                    render_preview,
                );
            }
            list.pop_clip();
            self.main.draw_bar(list, styles, self.scale, "defaultPane");
            list.color = WHITE;
            list.text(
                view.bundle
                    .format("launch.capacity", &[&self.last_capacity.to_string()]),
                layout.capacity,
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        } else if let Some(description) = self.description(view) {
            let p = self.main.widget();
            list.push_clip(self.main.area().rect());
            list.color = WHITE;
            list.text_wrapped(
                description,
                [p.x + p.width / 2.0, p.y + p.height / 2.0],
                p.width,
                self.scale,
                align::CENTER,
                FontKind::Default,
            );
            list.pop_clip();
            self.main.draw_bar(list, styles, self.scale, "defaultPane");
        }
        let allow = self.allow_resources(view);
        self.draw_requirements(list, view, styles, &layout);
        if !self.valid {
            list.color = WHITE;
            list.text(
                view.bundle.resolve("@sector.missingresources"),
                layout.missing,
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for ((hit, key, icon), icon_size) in FOOTER.into_iter().zip(self.footer_icon_sizes) {
            if !allow && matches!(hit, Hit::Max | Hit::Resources) {
                continue;
            }
            let b = self.footer(hit, allow);
            let enabled = self.footer_enabled(hit, settings);
            let over = !self.loadout.shown && b.contains(self.pointer[0], self.pointer[1]);
            let style = styles.get(if hit == Hit::Max { "togglet" } else { "defaultt" });
            let state = if !enabled {
                "disabled"
            } else if over && self.pressed == Some(hit) {
                "down"
            } else if hit == Hit::Max && settings.get_bool_or("maxresources", true) {
                "checked"
            } else if over {
                "over"
            } else {
                "up"
            };
            style.drawable(state).unwrap().draw(list, b, self.scale, 1.0);
            let [left, right, top, bottom] = self.button_padding.map(|v| v * self.scale);
            let x = b.x + left;
            let y = b.y + (b.height + bottom - top) / 2.0;
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list, icon_code(icon).unwrap(), [x + icon_size / 2.0, y],
            );
            let width = b.width - left - right - icon_size;
            list.color = style.color(if enabled { "fontColor" } else { "disabledFontColor" }).unwrap();
            list.text_wrapped(
                view.bundle.resolve(key),
                [x + icon_size + width / 2.0, y],
                width,
                self.scale,
                align::CENTER,
                FontKind::Default,
            );
        }
        if self.loadout.shown {
            self.loadout
                .draw(list, &view.logic.world.items, view.bundle, styles, metrics);
        }
    }
}
