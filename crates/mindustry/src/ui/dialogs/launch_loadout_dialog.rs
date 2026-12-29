// Source: core/src/mindustry/ui/dialogs/LaunchLoadoutDialog.java
use super::{
    loadout_dialog::{LoadoutAction, LoadoutCommand, LoadoutDialog},
    network_widgets::DialogFrame,
    research_dialog::CampaignView,
    schematic_preview::SchematicImage,
};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::scroll_pane::ScrollPane,
        settings::{SettingValue, Settings},
    },
    content::{ContentRegistry, Loadouts},
    ctype::ContentRef,
    game::{SchematicHandle, SchematicsLibrary, Universe},
    graphics::draw::{DrawList, FontKind, align},
    type_::{ItemSeq, ItemStack, SectorId},
    ui::{
        Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{Cursor, icon_code},
        icon_draw::centered,
        menu_builder::MenuAssetSource,
    },
};
use std::{io, rc::Rc};

pub struct LaunchLoadoutServices<'a> {
    pub universe: &'a mut Universe,
    pub settings: &'a mut Settings,
    pub registry: &'a ContentRegistry,
    pub schematics: &'a SchematicsLibrary,
    pub loadouts: &'a Loadouts,
    pub debug_select: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum LaunchLoadoutCommand {
    Closed,
    Resource(LoadoutCommand),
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
    editing: Vec<ItemStack>,
    editing_available: ItemSeq,
    frame: DialogFrame,
    pressed: Option<Hit>,
    cards: Vec<Bounds>,
    media: ScrollPane,
    supplies: ScrollPane,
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
            editing: Vec::new(),
            editing_available: ItemSeq::new(0),
            frame: DialogFrame::default(),
            pressed: None,
            cards: Vec::new(),
            media: ScrollPane::default(),
            supplies: ScrollPane::default(),
        }
    }
}
impl LaunchLoadoutDialog {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.loadout.resize(width, height, scale);
    }
    fn allow_resources(&self, view: &CampaignView<'_>) -> bool {
        let sector = view.sector(self.destination.unwrap());
        sector.allow_launch_loadout(
            &view.planets.all[sector.planet as usize],
            sector.preset.map(|id| &view.presets.all[id as usize]),
        )
    }
    fn allow_schematics(&self, view: &CampaignView<'_>) -> bool {
        let sector = view.sector(self.destination.unwrap());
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
        self.media = ScrollPane::default();
        self.supplies = ScrollPane::default();
        self.cards.clear();
        self.pressed = None;
        self.loadout.shown = false;
        let source = view.sector(from);
        let planet = &view.planets.all[from.planet as usize];
        self.available = view.sector_items(source);
        let mut resources = services
            .universe
            .get_launch_resources(services.settings, services.registry)
            .map_err(io::Error::other)?
            .copy();
        if planet.allow_launch_loadout {
            for item in &view.logic.world.items {
                if !item.is_on_planet(Some(planet.id), crate::content::Planets::SUN) {
                    resources.set(item.id, 0);
                }
            }
            services.universe.update_launch_resources(
                resources,
                services.settings,
                services.registry,
            )?;
        }
        let block = view.logic.world.resolve_block(&core);
        self.selected = Some(
            services
                .universe
                .get_loadout(
                    &block.name,
                    services.settings,
                    // An empty core list is not the tools-only "no Schematics" case.
                    Some(
                        services
                            .schematics
                            .loadouts()
                            .get(&core)
                            .map(Vec::as_slice)
                            .unwrap_or_default(),
                    ),
                    Rc::clone(&services.loadouts.basic_shard),
                )
                .unwrap_or_else(|| {
                    Rc::clone(
                        &services.schematics.loadouts()[&view
                            .logic
                            .world
                            .block_ref(crate::content::Blocks::CORE_SHARD)][0],
                    )
                }),
        );
        self.choices.clear();
        if self.allow_schematics(view) {
            let mut cores: Vec<_> = services.schematics.loadouts().keys().cloned().collect();
            cores.sort_unstable_by_key(|reference| view.logic.world.resolve_block(reference).id);
            for candidate in cores {
                if view.logic.world.resolve_block(&candidate).size > block.size {
                    continue;
                }
                for schematic in &services.schematics.loadouts()[&candidate] {
                    if schematic.borrow().tiles.iter().all(|tile| {
                        let block = view.logic.world.resolve_block(&tile.block);
                        block.supports_env(planet.default_env)
                            && block.is_on_planet(Some(planet.id), crate::content::Planets::SUN)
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
            .find_core(&view.logic.world.blocks)
            .map_err(io::Error::other)?;
        self.last_capacity =
            (view.planets.all[self.from.unwrap().planet as usize].launch_capacity_multiplier
                * view.logic.world.resolve_block(&core).item_capacity as f32) as i32;
        self.schematic_items =
            selected.requirements(&view.logic.world.blocks, view.logic.world.item_count);
        drop(selected);
        let mut resources = services
            .universe
            .get_launch_resources(services.settings, services.registry)
            .map_err(io::Error::other)?
            .copy();
        resources.min(self.last_capacity);
        if !self.allow_resources(view) {
            resources.clear();
            if view.sector(self.destination.unwrap()).preset.is_some() {
                resources.add_seq(
                    self.forced_resources
                        .as_ref()
                        .expect("Preset launch resources are prepared from its real map rules"),
                );
            }
        } else if services.settings.get_bool_or("maxresources", true) {
            for item in &view.logic.world.items {
                resources.set(
                    item.id,
                    (self.available.get(item.id) - self.schematic_items.get(item.id))
                        .clamp(0, self.last_capacity),
                );
            }
        }
        self.resources = resources.copy();
        services.universe.update_launch_resources(
            resources,
            services.settings,
            services.registry,
        )?;
        self.total = self.schematic_items.copy();
        self.total.add_seq(&self.resources);
        self.valid = self.available.has_seq(&self.total) || services.debug_select;
        Ok(())
    }
    pub fn launch_completed(&mut self) {
        self.shown = false;
    }
    pub(super) fn act(&mut self, delta: f32) {
        if self.shown {
            self.loadout.act(delta);
            self.media.act(delta);
            self.supplies.act(delta);
        }
    }
    fn rows(&self) -> bool {
        self.mobile && self.frame.height > self.frame.width
    }
    fn columns(&self) -> usize {
        ((self.frame.width / (230.0 * self.frame.scale)) as usize).max(1)
    }
    fn footer(&self, hit: Hit, allow_resources: bool) -> Bounds {
        let s = self.frame.scale;
        let last = if allow_resources { 3 } else { 1 };
        let columns = if !self.rows() {
            last + 1
        } else if allow_resources {
            3
        } else {
            2
        };
        let left = (self.frame.width - (columns as f32 * 164.0 - 4.0) * s) / 2.0;
        if self.rows() && hit == Hit::Launch {
            return Bounds::new(left, 8.0 * s, 324.0 * s, 64.0 * s);
        }
        let index = match hit {
            Hit::Back => 0,
            Hit::Max => 1,
            Hit::Resources => 2,
            Hit::Launch => last,
            Hit::Schematic(_) => unreachable!(),
        };
        Bounds::new(
            left + index as f32 * 164.0 * s,
            if self.rows() { 76.0 } else { 8.0 } * s,
            160.0 * s,
            64.0 * s,
        )
    }
    fn enabled(&self, hit: Hit, settings: &Settings) -> bool {
        match hit {
            Hit::Launch => self.valid,
            Hit::Resources => !settings.get_bool_or("maxresources", true),
            _ => true,
        }
    }
    fn hit(&self, view: &CampaignView<'_>, settings: &Settings) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        let allow = self.allow_resources(view);
        for hit in [Hit::Back, Hit::Max, Hit::Resources, Hit::Launch] {
            if !allow && matches!(hit, Hit::Max | Hit::Resources) {
                continue;
            }
            if self.enabled(hit, settings) && self.footer(hit, allow).contains(x, y) {
                return Some(hit);
            }
        }
        if self.media.area.contains(x, y) {
            return self
                .cards
                .iter()
                .position(|card| card.contains(x, y))
                .map(Hit::Schematic);
        }
        None
    }
    fn scroll(&mut self, dx: f32, dy: f32) {
        let [x, y] = self.frame.pointer;
        if self.supplies.area.contains(x, y) {
            self.supplies.wheel(dx, dy);
        } else if self.media.area.contains(x, y) {
            self.media.wheel(dx, dy);
        }
    }
    pub fn scroll_horizontal(&mut self, amount: f32) {
        if self.loadout.shown {
            self.loadout.scroll_horizontal(amount);
        } else {
            self.scroll(amount, 0.0);
        }
    }
    pub fn hide_resources(
        &mut self,
        view: &CampaignView<'_>,
        services: &mut LaunchLoadoutServices<'_>,
    ) -> io::Result<()> {
        self.loadout.hide(&mut self.editing);
        services.universe.update_launch_resources(
            ItemSeq::from_stacks(view.logic.world.item_count, &self.editing),
            services.settings,
            services.registry,
        )?;
        self.update(view, services)
    }
    pub fn input(
        &mut self,
        event: UiInput,
        view: &CampaignView<'_>,
        services: &mut LaunchLoadoutServices<'_>,
    ) -> io::Result<Option<LaunchLoadoutCommand>> {
        if self.loadout.shown {
            match self.loadout.input(event, Some(&self.editing_available)) {
                Some(LoadoutAction::Hide) => self.hide_resources(view, services)?,
                Some(LoadoutAction::Reset) => {
                    self.editing.clear();
                    let planet = self.from.unwrap().planet;
                    self.loadout
                        .reseed(&self.editing, &view.logic.world.items, |item| {
                            view.unlocked_local(&item.content_value())
                                && item.is_on_planet(Some(planet), crate::content::Planets::SUN)
                        });
                }
                Some(LoadoutAction::Command(command)) => {
                    return Ok(Some(LaunchLoadoutCommand::Resource(command)));
                }
                _ => {}
            }
            return Ok(None);
        }
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.media.drag(self.frame.pointer) || self.supplies.drag(self.frame.pointer) {
                    self.pressed = None;
                }
            }
            UiInput::PointerDown => {
                let point = self.frame.pointer;
                if self.media.press(point, true) || self.supplies.press(point, true) {
                    self.pressed = None;
                } else {
                    self.pressed = self.hit(view, services.settings);
                }
            }
            UiInput::PointerUp => {
                if self.media.release(self.frame.pointer)
                    | self.supplies.release(self.frame.pointer)
                {
                    self.pressed = None;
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
                            self.editing = self.resources.to_seq();
                            self.editing_available = self.available.copy();
                            for stack in &self.schematic_items {
                                self.editing_available.remove(stack.item, stack.amount);
                            }
                            let planet = self.from.unwrap().planet;
                            self.loadout.mobile = self.mobile;
                            self.loadout.show(
                                self.last_capacity,
                                &self.editing,
                                &view.logic.world.items,
                                |item| {
                                    view.unlocked_local(&item.content_value())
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
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                self.shown = false;
                return Ok(Some(LaunchLoadoutCommand::Closed));
            }
            UiInput::Scroll { amount } => self.scroll(0.0, amount),
            _ => {}
        }
        Ok(None)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        settings: &Settings,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
        render_preview: &mut impl FnMut(&SchematicHandle, &mut DrawList, Bounds),
    ) {
        if !self.shown {
            return;
        }
        self.frame
            .background(list, view.bundle, styles, "@configure");
        let source = view.sector(self.from.unwrap());
        let name = source.name(
            &view.planets.all[source.planet as usize],
            source.preset.map(|id| &view.presets.all[id as usize]),
        );
        let schematics = self.allow_schematics(view);
        let description = view
            .sector(self.destination.unwrap())
            .preset
            .and_then(|id| view.presets.all[id as usize].description.as_deref());
        let allow = self.allow_resources(view);
        let s = self.frame.scale;
        let center = self.frame.width / 2.0;
        let width = self.frame.width - 24.0 * s;
        let line = metrics.line_height(FontKind::Default, s);
        let top = self.frame.height - 68.0 * s;
        let bottom = if self.rows() { 150.0 } else { 82.0 } * s;
        let style = styles.get("defaultPane");
        self.media.set_style(style, atlas, s);
        self.media.set_scrolling_disabled(schematics, false);
        self.supplies.set_style(style, atlas, s);
        self.cards.clear();

        // Arc's resource table has four icon/label pairs per row. Every label
        // cell shares the preferred width of the longest value in its column.
        let mut widths = [0.0_f32; 4];
        let mut entries = Vec::new();
        for stack in &self.total {
            let payload = self.resources.get(stack.item);
            let cost = self.schematic_items.get(stack.item);
            let total = if allow {
                format!("{}[gray] ({payload} + {cost})", stack.amount)
            } else {
                stack.amount.to_string()
            };
            let amount = self.available.get(stack.item);
            let text = if amount >= stack.amount {
                total
            } else {
                format!("[scarlet]{amount}[lightgray]/{total}")
            };
            let col = entries.len() % 4;
            widths[col] = widths[col].max(30.0 * s + metrics.width(&text, FontKind::Default, s));
            entries.push((stack.item, text));
        }
        let item_width = widths.iter().sum::<f32>();
        let row_height = line.max(24.0 * s);
        let item_height = entries.len().div_ceil(4) as f32 * row_height;
        let item_bar = if item_width > width {
            atlas.region("scroll-knob-horizontal-black").height * s
        } else {
            0.0
        };
        let cols = self.columns();
        let grid_height = self.choices.len().div_ceil(cols) as f32 * 208.0 * s;
        let available = (top - bottom - if schematics { 3.0 } else { 2.0 } * line).max(0.0);
        let preferred = item_height + item_bar;
        let item_space = if schematics && grid_height + preferred > available {
            available * preferred / (grid_height + preferred)
        } else {
            preferred.min(available)
        };
        let media_space = if schematics {
            grid_height.min(available - item_space)
        } else if description.is_some() {
            available - item_space
        } else {
            0.0
        };
        let mut y = top - (available - item_space - media_space) / 2.0;
        list.color = WHITE;
        list.text(
            view.bundle.format("launch.from", &[&name]),
            [center, y - line / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        y -= line;
        if schematics {
            let pane = Bounds::new(center - width / 2.0, y - media_space, width, media_space);
            let grid_width = cols.min(self.choices.len()) as f32 * 208.0 * s;
            let grid = self.media.layout(pane, [grid_width, grid_height]);
            let left = grid.x + (grid.width - grid_width) / 2.0;
            let [x, py] = self.frame.pointer;
            list.push_clip(self.media.area.rect());
            let [l, r, t, b] = atlas.drawable_padding("button").map(|pad| pad * s);
            for (index, schematic) in self.choices.iter().enumerate() {
                let card = Bounds::new(
                    left + (index % cols) as f32 * 208.0 * s + 4.0 * s,
                    grid.y + grid.height - (index / cols + 1) as f32 * 208.0 * s + 4.0 * s,
                    200.0 * s,
                    200.0 * s,
                );
                self.cards.push(card);
                let hover = self.media.area.contains(x, py) && card.contains(x, py);
                let state = if hover && self.pressed == Some(Hit::Schematic(index)) {
                    "down"
                } else if Rc::ptr_eq(self.selected.as_ref().unwrap(), schematic) {
                    "checked"
                } else if hover {
                    "over"
                } else {
                    "up"
                };
                list.cursor_hit(card.rect(), Cursor::Hand);
                styles
                    .get("togglet")
                    .drawable(state)
                    .unwrap()
                    .draw(list, card, s, 1.0);
                let preview = Bounds::new(
                    card.x + l,
                    card.y + b,
                    card.width - l - r,
                    card.height - t - b,
                );
                SchematicImage::default().draw(
                    list,
                    schematic,
                    preview,
                    s,
                    hover && preview.contains(x, py),
                    render_preview,
                );
            }
            list.pop_clip();
            self.media.draw_bars(list, style, s, WHITE);
            y -= media_space;
            list.color = WHITE;
            list.text(
                view.bundle
                    .format("launch.capacity", &[&self.last_capacity.to_string()]),
                [center, y - line / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            y -= line;
        } else if let Some(description) = description {
            let pad = 10.0 * s;
            let pane = Bounds::new(
                center - width / 2.0 + pad,
                y - media_space + pad,
                width - 2.0 * pad,
                media_space - 2.0 * pad,
            );
            let mut label_width = pane.width;
            let mut height = metrics.wrapped_height(description, FontKind::Default, s, label_width);
            if height > pane.height {
                label_width -= atlas.region("scroll-knob-vertical-black").width * s;
                height = metrics.wrapped_height(description, FontKind::Default, s, label_width);
            }
            let widget = self.media.layout(pane, [label_width, height]);
            list.push_clip(self.media.area.rect());
            list.color = WHITE;
            list.text_wrapped(
                description,
                [
                    widget.x + widget.width / 2.0,
                    widget.y + widget.height / 2.0,
                ],
                widget.width,
                s,
                align::CENTER,
                FontKind::Default,
            );
            list.pop_clip();
            self.media.draw_bars(list, style, s, WHITE);
            y -= media_space;
        }
        let bar = if preferred > item_space {
            atlas.region("scroll-knob-vertical-black").width * s
        } else {
            0.0
        };
        let pane_width = (item_width + bar).min(width);
        let pane = Bounds::new(
            center - pane_width / 2.0,
            y - item_space,
            pane_width,
            item_space,
        );
        let widget = self.supplies.layout(pane, [item_width, item_height]);
        list.push_clip(self.supplies.area.rect());
        for (index, (id, text)) in entries.into_iter().enumerate() {
            let x = widget.x + widths[..index % 4].iter().sum::<f32>();
            let cy = widget.y + widget.height - ((index / 4) as f32 + 0.5) * row_height;
            let icon = view.logic.world.items[id as usize]
                .ui_icon
                .as_ref()
                .unwrap();
            let fit = 24.0 * s / icon.width.max(icon.height);
            list.color = WHITE;
            list.sprite(
                &icon.name,
                x + 12.0 * s,
                cy,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            list.text(
                text,
                [x + 26.0 * s, cy],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.supplies.draw_bars(list, style, s, WHITE);
        if !self.valid {
            list.color = WHITE;
            list.text(
                view.bundle.resolve("@sector.missingresources"),
                [center, y - item_space - line / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for (hit, key, icon) in [
            (Hit::Back, "@back", "left"),
            (Hit::Max, "@resources.max", "add"),
            (Hit::Resources, "@resources", "edit"),
            (Hit::Launch, "@launch.text", "ok"),
        ] {
            if !allow && matches!(hit, Hit::Max | Hit::Resources) {
                continue;
            }
            let b = self.footer(hit, allow);
            let enabled = self.enabled(hit, settings);
            let over = b.contains(self.frame.pointer[0], self.frame.pointer[1]);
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
            let style = if hit == Hit::Max {
                "togglet"
            } else {
                "defaultt"
            };
            styles
                .get(style)
                .drawable(state)
                .unwrap()
                .draw(list, b, s, 1.0);
            if enabled {
                list.cursor_hit(b.rect(), Cursor::Hand);
            }
            let text = view.bundle.resolve(key);
            let width = metrics.width(text, FontKind::Default, s);
            let cx = b.x + b.width / 2.0;
            let cy = b.y + b.height / 2.0;
            list.color = if enabled { WHITE } else { Color::GRAY };
            centered(
                list,
                icon_code(icon).unwrap(),
                [cx - width / 2.0 - 2.0 * s, cy],
            );
            list.text(
                text,
                [cx + 18.0 * s, cy],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        if self.loadout.shown {
            self.loadout
                .draw(list, &view.logic.world.items, view.bundle, styles, metrics, atlas);
        }
    }
}
