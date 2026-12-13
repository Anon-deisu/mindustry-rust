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
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
    },
    world::BuildingRef,
};
use std::{io, rc::Rc};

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
    Requirements,
}

const FOOTER: [(Hit, &str, &str); 4] = [
    (Hit::Back, "@back", "left"),
    (Hit::Max, "@resources.max", "add"),
    (Hit::Resources, "@resources", "edit"),
    (Hit::Launch, "@launch.text", "ok"),
];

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
    scroll: f32,
    button_padding: [f32; 4],
    footer_icon_sizes: [f32; 4],
    requirements: ScrollPane,
    description_scroll: f32,
    description_height: f32,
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
            scroll: 0.0,
            button_padding: [0.0; 4],
            footer_icon_sizes: [0.0; 4],
            requirements: ScrollPane::default(),
            description_scroll: 0.0,
            description_height: 0.0,
        }
    }
}
impl LaunchLoadoutDialog {
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl crate::ui::menu_builder::MenuAssetSource) {
        self.loadout.set_text_styles(styles, assets);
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
        self.requirements.style.v_scroll = Some(metric("scroll"));
        self.requirements.style.v_knob = Some(metric("scroll-knob-vertical-black"));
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
        self.clamp_scroll();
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
        self.scroll = 0.0;
        self.requirements = ScrollPane {
            style: self.requirements.style,
            overscroll: [false; 2],
            ..ScrollPane::default()
        };
        self.description_scroll = 0.0;
        self.description_height = 0.0;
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
                        &services.schematics.loadouts()[&view.logic.world.block_ref(crate::content::Blocks::CORE_SHARD)][0],
                    )
                }),
        );
        self.choices.clear();
        if self.allow_schematics(view) {
            let mut cores: Vec<_> = services.schematics.loadouts().keys().cloned().collect();
            cores.sort_unstable_by_key(|reference| view.logic.world.resolve_block(reference).id());
            for candidate in cores {
                if view.logic.world.resolve_block(&candidate).size > block.size {
                    continue;
                }
                for schematic in &services.schematics.loadouts()[&candidate] {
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
        self.clamp_scroll();
        Ok(())
    }
    pub fn launch_completed(&mut self) {
        self.shown = false;
    }
    fn rows(&self) -> bool {
        self.mobile && self.viewport[1] > self.viewport[0]
    }
    fn columns(&self) -> usize {
        ((self.viewport[0] / (230.0 * self.scale)) as usize).max(1)
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            8.0 * self.scale,
            245.0 * self.scale,
            self.viewport[0] - 16.0 * self.scale,
            self.viewport[1] - 355.0 * self.scale,
        )
    }
    fn resources_pane(&self) -> Bounds {
        let bottom = if self.rows() { 171.0 } else { 115.0 } * self.scale;
        Bounds::new(
            8.0 * self.scale,
            bottom,
            self.viewport[0] - 16.0 * self.scale,
            213.0 * self.scale - bottom,
        )
    }
    fn clamp_scroll(&mut self) {
        let schematics_height =
            self.choices.len().div_ceil(self.columns()) as f32 * 208.0 * self.scale;
        self.scroll = self
            .scroll
            .clamp(0.0, (schematics_height - self.pane().height).max(0.0));
        self.description_scroll = self
            .description_scroll
            .clamp(0.0, (self.description_height - self.pane().height).max(0.0));
    }
    fn card(&self, index: usize) -> Bounds {
        let p = self.pane();
        let columns = self.columns();
        // Arc Table centers the occupied columns and rows. Each button has
        // four units of padding on all sides, including the two outside edges.
        let pitch = 208.0 * self.scale;
        let width = columns.min(self.choices.len()) as f32 * pitch;
        let height = self.choices.len().div_ceil(columns) as f32 * pitch;
        let left = (p.width - width) / 2.0;
        let top = (p.height - height).max(0.0) / 2.0;
        let size = (200.0 * self.scale).round();
        Bounds::new(
            p.x + (left + (index % columns) as f32 * pitch + 4.0 * self.scale).round(),
            p.y + p.height + self.scroll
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
        let count = if allow_resources { 4 } else { 2 };
        let index = match hit {
            Hit::Back => 0,
            Hit::Max => 1,
            Hit::Resources => 2,
            Hit::Launch => count - 1,
            _ => unreachable!(),
        };
        if self.rows() && hit == Hit::Launch {
            Bounds::new(
                self.viewport[0] / 2.0 - 162.0 * self.scale,
                8.0 * self.scale,
                324.0 * self.scale,
                64.0 * self.scale,
            )
        } else {
            Bounds::new(
                self.viewport[0] / 2.0 - count as f32 * 82.0 * self.scale
                    + index as f32 * 164.0 * self.scale,
                if self.rows() {
                    76.0 * self.scale
                } else {
                    8.0 * self.scale
                },
                160.0 * self.scale,
                64.0 * self.scale,
            )
        }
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
        if self.resources_pane().contains(x, y) {
            return Some(Hit::Requirements);
        }
        if self.allow_schematics(view) && self.pane().contains(x, y) {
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
        match event {
            UiInput::PointerMoved { x, y } => {
                if self.pressed == Some(Hit::Requirements) {
                    let pane = self.resources_pane();
                    if !self.requirements.pointer_dragged(x - pane.x, y - pane.y, 0) {
                        self.requirements.pan(x - self.pointer[0], y - self.pointer[1]);
                    }
                }
                self.pointer = [x, y];
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(view, services.settings);
                if self.pressed == Some(Hit::Requirements) {
                    let pane = self.resources_pane();
                    self.requirements.pointer_down(
                        self.pointer[0] - pane.x, self.pointer[1] - pane.y, 0, true,
                    );
                }
            }
            UiInput::PointerUp => {
                self.requirements.pointer_up(0);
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
                        Some(Hit::Requirements) | None => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                self.shown = false;
                return Ok(Some(LaunchLoadoutCommand::Closed));
            }
            UiInput::Scroll { amount } => {
                let [x, y] = self.pointer;
                if self.resources_pane().contains(x, y) {
                    self.requirements.wheel(0.0, amount);
                } else if self.allow_schematics(view) && self.pane().contains(x, y) {
                    self.scroll += amount * 40.0 * self.scale;
                } else if self.pane().contains(x, y) {
                    self.description_scroll += amount * 40.0 * self.scale;
                }
                self.clamp_scroll();
            }
            _ => {}
        }
        Ok(None)
    }
    fn draw_requirements(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        allow: bool,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let icon_size = 24.0 * s;
        let row_height = icon_size.max(metrics.line_height(FontKind::Default, s));
        let mut cells = Vec::new();
        let mut widths = [0.0_f32; 4];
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
            // Arc Table uses the widest label in each of the four columns.
            let column = cells.len() % 4;
            let label_width = metrics.width(&text, FontKind::Default, s);
            widths[column] = widths[column].max(icon_size + (2.0 + 4.0) * s + label_width);
            cells.push((reference, text));
        });

        let pane = self.resources_pane();
        let width = widths.iter().sum::<f32>();
        let height = cells.len().div_ceil(4) as f32 * row_height;
        let scroll = &mut self.requirements;
        scroll.layout(pane.width, pane.height, [width, height]);
        scroll.set_scroll(1, scroll.amount[1]);
        scroll.update_visual_scroll();
        scroll.prepare_draw();
        let [dx, dy] = scroll.widget_position();
        let left = pane.x + dx + (scroll.widget_size[0] - width) / 2.0;
        let top = pane.y + dy + (scroll.widget_size[1] + height) / 2.0;
        let area = scroll.widget_area;
        list.push_clip([pane.x + area.x, pane.y + area.y, area.width, area.height]);
        for (index, (reference, text)) in cells.into_iter().enumerate() {
            let x = left + widths[..(index % 4)].iter().sum::<f32>();
            let y = top - (index / 4) as f32 * row_height - row_height / 2.0;
            let icon = items.resolve(&reference).ui_icon.as_ref().unwrap();
            list.color = WHITE;
            list.sprite(&icon.name, x + icon_size / 2.0, y, icon_size, icon_size, 0.0);
            list.text(
                text,
                [x + icon_size + 2.0 * s, y],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        if scroll.scroll[1] {
            for (key, b) in [("vScroll", scroll.v_scroll_bounds), ("vScrollKnob", scroll.v_knob_bounds)] {
                styles.get("defaultPane").drawable(key).unwrap().draw(
                    list, Bounds::new(pane.x + b.x, pane.y + b.y, b.width, b.height), s, 1.0,
                );
            }
        }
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
        let description = view
            .sector(self.destination.unwrap())
            .preset
            .and_then(|id| view.presets.all[id as usize].description.as_deref());
        self.description_height = description.map_or(0.0, |description| {
            metrics.wrapped_height(
                description,
                FontKind::Default,
                self.scale,
                self.pane().width - 20.0 * self.scale,
            )
        });
        self.clamp_scroll();
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
        list.color = WHITE;
        list.text(
            view.bundle.resolve("@configure"),
            [self.viewport[0] / 2.0, self.viewport[1] - 32.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let source = &*view.sector(self.from.unwrap());
        let name = source.name(
            &view.planets.all[source.planet as usize],
            source.preset.map(|id| &view.presets.all[id as usize]),
        );
        list.text(
            view.bundle.format("launch.from", &[&name]),
            [self.viewport[0] / 2.0, self.viewport[1] - 82.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        if self.allow_schematics(view) {
            list.push_clip(self.pane().rect());
            for (index, schematic) in self.choices.iter().enumerate() {
                let b = self.card(index);
                let selected = Rc::ptr_eq(self.selected.as_ref().unwrap(), schematic);
                let [x, y] = self.pointer;
                let over = self.pane().contains(x, y) && b.contains(x, y);
                let state = if over && self.pressed == Some(Hit::Schematic(index)) {
                    "down"
                } else if selected {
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
            list.color = WHITE;
            list.text(
                view.bundle
                    .format("launch.capacity", &[&self.last_capacity.to_string()]),
                [self.viewport[0] / 2.0, 226.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        } else if let Some(description) = description {
            let p = self.pane();
            list.push_clip(p.rect());
            list.color = WHITE;
            list.text_wrapped(
                description,
                [
                    self.viewport[0] / 2.0,
                    p.y + p.height + self.description_scroll,
                ],
                p.width - 20.0 * self.scale,
                self.scale,
                align::TOP | align::CENTER,
                FontKind::Default,
            );
            list.pop_clip();
        }
        let allow = self.allow_resources(view);
        self.draw_requirements(list, view, allow, styles, metrics);
        if !self.valid {
            list.color = rgba(0xff341cff);
            list.text(
                view.bundle.resolve("@sector.missingresources"),
                [
                    self.viewport[0] / 2.0,
                    if self.rows() { 154.0 } else { 98.0 } * self.scale,
                ],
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
