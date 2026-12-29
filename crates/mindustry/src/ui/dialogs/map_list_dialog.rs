// Source: core/src/mindustry/ui/dialogs/MapListDialog.java
use super::{
    base_dialog::{BaseDialogLayout, draw_dialog_button},
    map_filters_dialog::{MapFiltersDialog, MapPlanet},
    network_widgets::{DialogFields, DialogFrame, DialogTooltips},
};
use crate::{
    arc::scene::ui::{scroll_pane::ScrollPane, tooltip::TooltipTarget},
    content::{ContentRegistry, Planets},
    ctype::ContentType,
    game::{Gamemode, Waves},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    maps::{Map, map::MapRef},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, ellipsis},
        fonts::{Cursor, icon_code},
        fragments::menu_fragment::MenuPlatform,
        menu_builder::MenuAssetSource,
    },
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io,
    rc::Rc,
    time::UNIX_EPOCH,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapPriority {
    Name,
    Custom,
    Builtin,
    #[default]
    Recent,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MapViewSettings {
    pub show_built_in: bool,
    pub show_custom: bool,
    pub show_modded: bool,
    pub search_author: bool,
    pub search_description: bool,
    pub search_modname: bool,
    pub priority: MapPriority,
    pub planets: Vec<String>,
}

impl Default for MapViewSettings {
    fn default() -> Self {
        Self {
            show_built_in: true,
            show_custom: true,
            show_modded: true,
            search_author: false,
            search_description: false,
            search_modname: false,
            priority: MapPriority::Recent,
            planets: Vec::new(),
        }
    }
}

/// MapListDialog only includes modes with a registered mode icon. Unlike
/// LoadDialog, it does not substitute the terrain icon for Sandbox.
pub(super) fn mode_icons() -> impl Iterator<Item = (Gamemode, char)> {
    Gamemode::ALL.into_iter().filter_map(|mode| {
        let name = match mode {
            Gamemode::Survival => "modeSurvival",
            Gamemode::Sandbox => "modeSandbox",
            Gamemode::Attack => "modeAttack",
            Gamemode::Pvp => "modePvp",
            Gamemode::Editor => "modeEditor",
        };
        icon_code(name).map(|glyph| (mode, glyph))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Filter,
    Map(usize),
}

pub struct MapListDialog {
    pub filters: MapFiltersDialog,
    pub shown: bool,
    pub title: String,
    pub display_type: bool,
    pub footer_slots: usize,
    pub maps: Vec<Map>,
    pub settings: Rc<RefCell<MapViewSettings>>,
    pub modes: Vec<Gamemode>,
    pub search_string: String,
    pub previews: HashMap<MapRef, TextureRegion>,
    pub mobile: bool,
    available_planets: Vec<MapPlanet>,
    map_planets: HashMap<MapRef, String>,
    modified: HashMap<MapRef, i64>,
    frame: DialogFrame,
    scroll: ScrollPane,
    field: DialogFields<1>,
    tooltips: DialogTooltips,
    filter_button: Bounds,
    cells: Vec<(usize, Bounds)>,
    footer: Bounds,
    pressed: Option<Hit>,
}

impl MapListDialog {
    pub fn new(title: impl Into<String>, display_type: bool) -> Self {
        Self {
            filters: MapFiltersDialog::default(),
            shown: false,
            title: title.into(),
            display_type,
            footer_slots: 1,
            maps: Vec::new(),
            settings: Rc::default(),
            modes: Vec::new(),
            search_string: String::new(),
            previews: HashMap::new(),
            mobile: false,
            available_planets: Vec::new(),
            map_planets: HashMap::new(),
            modified: HashMap::new(),
            frame: DialogFrame::default(),
            scroll: ScrollPane::default(),
            field: DialogFields::new([50]),
            tooltips: DialogTooltips::default(),
            filter_button: Bounds::default(),
            cells: Vec::new(),
            footer: Bounds::default(),
            pressed: None,
        }
    }

    pub fn set_maps(&mut self, maps: Vec<Map>) {
        self.modified.clear();
        self.cells.clear();
        for map in &maps {
            // Java File.lastModified returns zero when the file cannot be queried.
            let millis = map
                .file
                .metadata()
                .and_then(|data| data.modified())
                .ok()
                .map(|time| match time.duration_since(UNIX_EPOCH) {
                    Ok(value) => value.as_millis() as i64,
                    Err(value) => -(value.duration().as_millis() as i64),
                })
                .unwrap_or(0);
            self.modified.insert(map.reference(), millis);
        }
        self.maps = maps;
    }

    pub fn set_planets(&mut self, planets: &Planets) {
        let sun = &planets.all[Planets::SUN as usize];
        self.available_planets = std::iter::once(sun)
            .chain(planets.all.iter().filter(|planet| planet.accessible))
            .map(|planet| MapPlanet {
                name: planet.name.clone(),
                localized_name: planet.localized_name.clone(),
                icon_color: planet.icon_color,
            })
            .collect();
    }

    /// Parse real map rules only when an available planet is selected. This
    /// includes Map.rules' scorching-environment remap and data-patched planets.
    pub fn prepare_planet_filters(
        &mut self,
        registry: &ContentRegistry,
        waves: &mut Waves,
    ) -> Result<(), String> {
        if !self.shown || !self.has_planet_filter(&self.settings.borrow()) {
            return Ok(());
        }
        for map in &self.maps {
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.map_planets.entry(map.reference())
            {
                let id = map.rules(registry, waves)?.planet;
                entry.insert(registry.name(ContentType::Planet, id).unwrap().to_owned());
            }
        }
        Ok(())
    }

    fn has_planet_filter(&self, settings: &MapViewSettings) -> bool {
        self.available_planets
            .iter()
            .any(|p| settings.planets.contains(&p.name))
    }

    pub fn show(&mut self) {
        self.shown = true;
        self.setup();
        self.field.fields[0].set_focused(!self.mobile);
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.map_planets.clear();
        self.scroll.cancel();
    }
    pub(crate) fn setup(&mut self) {
        self.search_string.clear();
        self.field = DialogFields::new([50]);
        self.scroll = ScrollPane::default();
        self.scroll.set_scrolling_disabled(true, false);
        self.cells.clear();
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) -> bool {
        let changed = self.frame.width != width || self.frame.height != height;
        self.filters.resize(width, height, scale);
        self.frame.resize(width, height, scale);
        changed
    }
    pub fn act(&mut self, delta: f32) {
        self.scroll.act(delta);
        if self.filters.shown {
            self.filters.act(
                delta,
                &mut self.settings.borrow_mut(),
                &self.available_planets,
            );
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.filters.shown {
            return None;
        }
        self.field.focus_id(&[0])
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.field.cancel_native_repeat(id);
    }
    pub(crate) fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }
    pub fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        if self.filters.shown {
            return self.filters.tooltip_targets(bundle);
        }
        vec![
            self.tooltips
                .target(0, self.filter_button, bundle.resolve("@editor.filters")),
        ]
    }

    pub fn filtered_indices(&self, bundle: &Bundle) -> Vec<usize> {
        let settings = self.settings.borrow();
        let search = self.search_string.to_lowercase();
        let mut distinct = HashSet::new();
        let mut result = Vec::new();
        // The source concatenates selected subsets in this order before distinct
        // and stable sort. A modded custom map can belong to two subsets.
        for (enabled, kind) in [
            (settings.show_custom, 0),
            (settings.show_built_in, 1),
            (settings.show_modded, 2),
        ] {
            if !enabled {
                continue;
            }
            for (index, map) in self.maps.iter().enumerate() {
                let include = match kind {
                    0 => map.custom,
                    1 => !map.custom && map.source_mod.is_none(),
                    _ => map.source_mod.is_some(),
                };
                if include && distinct.insert(map.reference()) {
                    result.push(index);
                }
            }
        }
        result.sort_by(|&a, &b| {
            let a = &self.maps[a];
            let b = &self.maps[b];
            let name = || {
                a.localized(bundle)
                    .name()
                    .encode_utf16()
                    .cmp(b.localized(bundle).name().encode_utf16())
            };
            let recent = || self.modified[&b.reference()].cmp(&self.modified[&a.reference()]);
            match settings.priority {
                MapPriority::Name => name(),
                MapPriority::Custom => b.custom.cmp(&a.custom).then_with(recent),
                MapPriority::Builtin => a.custom.cmp(&b.custom).then_with(recent),
                MapPriority::Recent => recent().then_with(name),
            }
        });
        let filter_planets = self.has_planet_filter(&settings);
        result.retain(|&index| {
            let map = &self.maps[index];
            if filter_planets {
                let planet = &self.map_planets[&map.reference()];
                if !self.available_planets.iter().any(|p| &p.name == planet)
                    || !settings.planets.contains(planet)
                {
                    return false;
                }
            }
            let labels = map.localized(bundle);
            self.modes
                .iter()
                .all(|mode| mode.valid(map.spawns, map.teams.len()))
                && (search.is_empty()
                    || labels.plain_name().to_lowercase().contains(&search)
                    || (settings.search_author
                        && labels.plain_author().to_lowercase().contains(&search))
                    || (settings.search_description
                        && labels.plain_description().to_lowercase().contains(&search))
                    || (settings.search_modname
                        && map.source_mod.as_ref().is_some_and(|source| {
                            crate::arc::util::strings::strip_colors(&source.display_name)
                                .to_lowercase()
                                .contains(&search)
                        })))
        });
        result
    }
    fn columns(&self) -> usize {
        ((self.frame.width / (230.0 * self.frame.scale)) as usize).max(1)
    }
    fn portrait_footer(&self) -> bool {
        self.display_type && self.frame.height > self.frame.width
    }
    pub fn footer_button_bounds(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let mut bounds = self.footer;
        if self.portrait_footer() && index == 0 {
            bounds.y += 64.0 * s;
            return bounds;
        }
        bounds.x += (index - usize::from(self.portrait_footer())) as f32 * 210.0 * s;
        bounds.width = 210.0 * s;
        bounds
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        if self.filter_button.contains(x, y) {
            return Some(Hit::Filter);
        }
        if self.footer_button_bounds(0).contains(x, y) {
            return Some(Hit::Back);
        }
        if self.scroll.area.contains(x, y) {
            return self
                .cells
                .iter()
                .find(|(_, bounds)| bounds.contains(x, y))
                .map(|(i, _)| Hit::Map(*i));
        }
        None
    }
    pub fn input(
        &mut self,
        input: UiInput,
        metrics: &impl TextMetrics,
    ) -> io::Result<(Vec<UiAction>, Option<usize>)> {
        if self.filters.shown {
            self.filters.input(
                input,
                &mut self.settings.borrow_mut(),
                &mut self.modes,
                &self.available_planets,
                self.mobile,
            );
            return Ok((Vec::new(), None));
        }
        let [x, y] = self.frame.pointer;
        let target = self.field.fields[0].bounds.contains(x, y).then_some(0);
        let changes = self
            .field
            .input(&[0], target, self.frame.pointer, &input, metrics)?;
        if let Some((_, text)) = changes.changed {
            self.search_string = text.to_lowercase();
            self.pressed = None;
        }
        let mut chosen = None;
        match input {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.scroll.drag([x, y]) {
                    self.pressed = None;
                }
            }
            UiInput::PointerDown => {
                self.pressed = if self.scroll.press(self.frame.pointer, true) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if !self.scroll.release(self.frame.pointer) && pressed == self.hit() {
                    match pressed {
                        Some(Hit::Back) => self.hide(),
                        Some(Hit::Filter) => self.filters.show(),
                        Some(Hit::Map(index)) => chosen = Some(index),
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => self.hide(),
            UiInput::Scroll { amount } => self.scroll.wheel(0.0, amount),
            _ => {}
        }
        Ok((changes.actions, chosen))
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        platform: MenuPlatform,
    ) {
        let s = self.frame.scale;
        let screen = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        let scene = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            screen.width - platform.margin_left - platform.margin_right,
            screen.height - platform.margin_top - platform.margin_bottom,
        );
        let style = styles.get("defaultDialog");
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, screen, s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, scene, s, 1.0);
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|pad| pad * s);
        let inner = Bounds::new(
            scene.x + left,
            scene.y + bottom,
            scene.width - left - right,
            scene.height - top - bottom,
        );
        let line = metrics.line_height(FontKind::Default, s);
        let layout = BaseDialogLayout::new(inner, Some(line), s);
        layout.draw_title(list, styles, bundle.resolve(&self.title), metrics);

        let zoom = icon_code("zoom").unwrap();
        let filter = icon_code("filter").unwrap();
        let zoom_width = assets.glyph_min_size(zoom, FontKind::Icon);
        let filter_width = assets.glyph_min_size(filter, FontKind::Icon);
        let field_height = (40.0 * s).max(zoom_width).max(filter_width);
        let field_y = layout.cont.y + layout.cont.height - field_height;
        let search = Bounds::new(
            layout.cont.x + zoom_width,
            field_y,
            layout.cont.width - zoom_width - filter_width,
            field_height,
        );
        self.filter_button =
            Bounds::new(search.x + search.width, field_y, filter_width, field_height);
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            zoom,
            [search.x - zoom_width * 0.5, field_y + field_height * 0.5],
        );
        let field = &mut self.field.fields[0];
        field.mobile = self.mobile;
        field.scale = s;
        field.message_text = Some(bundle.resolve("@editor.search").to_owned());
        field.set_bounds(search, metrics);
        self.field.draw(0, list, styles, metrics, assets);
        list.cursor_hit(self.filter_button.rect(), Cursor::Hand);
        let property = if self.pressed == Some(Hit::Filter) {
            "imageDownColor"
        } else if self
            .filter_button
            .contains(self.frame.pointer[0], self.frame.pointer[1])
        {
            "imageOverColor"
        } else {
            "imageUpColor"
        };
        list.color = styles.get("emptyi").color(property).unwrap();
        crate::ui::icon_draw::centered(
            list,
            filter,
            [
                self.filter_button.x + filter_width * 0.5,
                field_y + field_height * 0.5,
            ],
        );

        let portrait = self.portrait_footer();
        let footer_width = if portrait {
            420.0
        } else {
            self.footer_slots as f32 * 210.0
        } * s;
        self.footer = Bounds::new(
            inner.x + (inner.width - footer_width) * 0.5,
            inner.y + 6.0 * s,
            footer_width,
            64.0 * s,
        );
        let bottom = self.footer.y + if portrait { 128.0 } else { 64.0 } * s;
        let pane = Bounds::new(
            layout.cont.x + 28.0 * s,
            bottom,
            layout.cont.width - 28.0 * s,
            field_y - bottom,
        );
        let indices = self.filtered_indices(bundle);
        let columns = self.columns();
        let rows = indices.len().div_ceil(columns);
        let card_width = 200.0 * s;
        let kind_height = if self.display_type {
            line + 3.0 * s
        } else {
            0.0
        };
        // Two 9px margins, a 16px icon row padded 4, one line, a separator
        // padded 4, then a 180px preview stack and the optional map type.
        let height = (18.0 + 24.0 + 9.0 + 180.0) * s + line + kind_height;
        let stride = height + 8.0 * s;
        let total = if rows == 0 {
            line
        } else {
            rows as f32 * stride + 8.0 * s
        };
        let pane_style = styles.get("defaultPane");
        self.scroll.set_style(pane_style, assets, s);
        let widget = self.scroll.layout(pane, [0.0, total]);
        let occupied = columns.min(indices.len()) as f32;
        let first_x = widget.x
            + (widget.width - 12.0 * s - occupied * (card_width + 8.0 * s) + 8.0 * s) * 0.5;
        let first_y = widget.y + (widget.height + total) * 0.5;
        self.cells.clear();
        list.push_clip(self.scroll.area.rect());
        for (visible, index) in indices.iter().copied().enumerate() {
            let bounds = Bounds::new(
                first_x + (visible % columns) as f32 * (card_width + 8.0 * s),
                first_y - (visible / columns + 1) as f32 * stride,
                card_width,
                height,
            );
            if bounds.y + height <= self.scroll.area.y
                || bounds.y >= self.scroll.area.y + self.scroll.area.height
            {
                continue;
            }
            self.cells.push((index, bounds));
            let map = &self.maps[index];
            list.cursor_hit(bounds.rect(), Cursor::Hand);
            let over = self
                .scroll
                .area
                .contains(self.frame.pointer[0], self.frame.pointer[1])
                && bounds.contains(self.frame.pointer[0], self.frame.pointer[1]);
            let state = if over && self.pressed == Some(Hit::Map(index)) {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = WHITE;
            let top = bounds.y + height;
            for (i, (_, glyph)) in mode_icons()
                .filter(|(mode, _)| mode.valid(map.spawns, map.teams.len()))
                .enumerate()
            {
                list.glyph_drawable(
                    glyph,
                    FontKind::Default,
                    [
                        bounds.x + (13.0 + i as f32 * 24.0) * s,
                        top - 29.0 * s,
                        16.0 * s,
                        16.0 * s,
                    ],
                );
            }
            list.text(
                ellipsis(
                    map.localized(bundle).name(),
                    182.0 * s,
                    FontKind::Default,
                    metrics,
                    s,
                ),
                [bounds.x + bounds.width * 0.5, top - 33.0 * s - line * 0.5],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.color = Pal::GRAY;
            list.rect(
                bounds.x + 13.0 * s,
                top - 38.0 * s - line,
                bounds.width - 26.0 * s,
                s,
            );
            let side = 180.0 * s;
            crate::ui::border_image::BorderImage::default().draw_map(
                list,
                self.previews.get(&map.reference()),
                Bounds::new(
                    bounds.x + (bounds.width - side) / 2.0,
                    bounds.y + 9.0 * s + kind_height,
                    side,
                    side,
                ),
                s,
                true,
            );
            if self.display_type {
                let mod_name;
                let kind = if map.custom {
                    bundle.resolve("@custom")
                } else if map.workshop {
                    bundle.resolve("@workshop")
                } else if let Some(source) = &map.source_mod {
                    mod_name = format!("[lightgray]{}", source.display_name);
                    &mod_name
                } else {
                    bundle.resolve("@builtin")
                };
                list.color = crate::arc::graphics::Color::GRAY;
                list.text(
                    kind,
                    [
                        bounds.x + bounds.width * 0.5,
                        bounds.y + 9.0 * s + line * 0.5,
                    ],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        if indices.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@maps.none"),
                [
                    widget.x + (widget.width - 12.0 * s) * 0.5,
                    widget.y + widget.height * 0.5,
                ],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.scroll.draw_bars(list, pane_style, s, WHITE);
        self.frame.pressed = (self.pressed == Some(Hit::Back)).then_some(0);
        draw_dialog_button(
            &self.frame,
            list,
            styles,
            bundle,
            metrics,
            assets,
            0,
            self.footer_button_bounds(0),
            "@back",
            Some("left"),
        );
        list.reset();
        if self.filters.shown {
            self.filters.draw(
                list,
                &self.settings.borrow(),
                &self.modes,
                &self.available_planets,
                bundle,
                styles,
                metrics,
                assets,
                inner,
            );
        }
    }
}
