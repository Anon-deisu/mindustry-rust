// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
//! Game-data, planet-data, and confirmation dialogs. Storage mutations are dispatched only after
//! confirmation; the native owner reports completion before the UI leaves its pending state.

use super::{
    base_dialog::draw_dialog_button,
    network_widgets::DialogFrame,
    settings_menu_dialog::SettingsScroll,
};
use crate::{
    arc::graphics::Color,
    content::Planets,
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
        menus::{MenuCommand, Menus},
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameDataCommand {
    ExportData,
    ImportData,
    OpenFolder,
    ExportLogs,
    ClearAll,
    ClearSaves,
    ClearResearch,
    ClearCampaign,
    ClearPlanetResearch { planet: String },
    ClearPlanetCampaign { planet: String },
}

#[derive(Clone, Debug)]
pub struct GameDataPlanet {
    pub name: String,
    pub localized_name: String,
    pub icon_color: Color,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Data,
    Planet,
    PlanetSelection,
}

pub struct GameDataDialog {
    pub shown: bool,
    pub mobile: bool,
    pub planets: Vec<GameDataPlanet>,
    pub selected_planet: String,
    pub pending: Option<GameDataCommand>,
    pub(super) frame: DialogFrame,
    page: Page,
    pub(super) scroll: SettingsScroll,
}

impl Default for GameDataDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            planets: Vec::new(),
            selected_planet: "serpulo".into(),
            pending: None,
            frame: DialogFrame::default(),
            page: Page::Data,
            scroll: SettingsScroll::default(),
        }
    }
}

impl GameDataDialog {
    pub(crate) fn dialog_depth(&self) -> usize {
        if !self.shown {
            return 0;
        }
        match self.page {
            Page::Data => 1,
            Page::Planet => 2,
            Page::PlanetSelection => 3,
        }
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Projects the live content registry, including planets added by mods.
    pub fn set_planets(&mut self, planets: &Planets) {
        self.planets = planets
            .all
            .iter()
            .filter(|planet| {
                planet.generator.is_some() && !planet.sectors.is_empty() && planet.accessible
            })
            .map(|planet| GameDataPlanet {
                name: planet.name.clone(),
                localized_name: planet.localized_name.clone(),
                icon_color: planet.icon_color,
            })
            .collect();
    }

    pub fn show(&mut self) {
        self.shown = true;
        self.page = Page::Data;
        self.scroll = SettingsScroll::default();
        self.frame.pressed = None;
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.scroll.resize(self.pane(), self.content_height());
    }

    pub fn operation_completed(&mut self, command: &GameDataCommand) {
        self.pending = None;
        if matches!(
            command,
            GameDataCommand::ClearAll | GameDataCommand::ImportData
        ) {
            self.shown = false;
        }
    }

    pub fn operation_cancelled(&mut self) {
        self.pending = None;
    }

    fn planet(&self) -> &GameDataPlanet {
        self.planets
            .iter()
            .find(|planet| planet.name == self.selected_planet)
            .expect("Selected campaign planet is registered")
    }

    fn pane(&self) -> Bounds {
        let f = &self.frame;
        if self.page == Page::PlanetSelection {
            let p = self.selection_panel();
            return Bounds::new(
                p.x + 10.0 * f.scale,
                p.y + 82.0 * f.scale,
                p.width - 20.0 * f.scale,
                p.height - 92.0 * f.scale,
            );
        }
        let height = f.height - 150.0 * f.scale;
        let bar = if self.content_height() > height { SettingsScroll::WIDTH } else { 0.0 };
        let width = ((304.0 + bar) * f.scale).min(f.width);
        Bounds::new(
            (f.width - width) / 2.0,
            82.0 * f.scale,
            width,
            height,
        )
    }

    fn selection_panel(&self) -> Bounds {
        let columns = self.planets.len().min(4);
        let width = (110.0 * columns as f32 + 24.0).max(216.0) + 20.0;
        self.frame.center(width, self.content_height() / self.frame.scale + 92.0)
    }

    fn back_bounds(&self) -> Bounds {
        if self.page == Page::PlanetSelection {
            let p = self.selection_panel();
            Bounds::new(
                p.x + (p.width - 210.0 * self.frame.scale) / 2.0,
                p.y + 8.0 * self.frame.scale,
                210.0 * self.frame.scale,
                64.0 * self.frame.scale,
            )
        } else {
            self.frame.close_button()
        }
    }

    fn row_count(&self) -> usize {
        match self.page {
            Page::Data => {
                if self.mobile {
                    8
                } else {
                    9
                }
            }
            Page::Planet => 3,
            Page::PlanetSelection => self.planets.len().div_ceil(4),
        }
    }

    fn row_height(&self) -> f32 {
        (if self.page == Page::PlanetSelection {
            45.0
        } else {
            60.0
        }) * self.frame.scale
    }

    fn content_height(&self) -> f32 {
        self.row_count() as f32 * self.row_height() + 24.0 * self.frame.scale
    }

    fn table(&self) -> Bounds {
        let p = self.pane();
        let total = self.content_height();
        let width = SettingsScroll::content_width(p, total, self.frame.scale);
        let top = p.y + p.height - (p.height - total).max(0.0) / 2.0 + self.scroll.offset(p, total);
        Bounds::new(p.x, top - total, width, total)
    }

    fn row(&self, index: usize) -> Bounds {
        let table = self.table();
        let inset = 12.0 * self.frame.scale;
        let height = self.row_height();
        let left = table.x + inset;
        let width = table.width - 2.0 * inset;
        let top = table.y + table.height - inset;
        if self.page == Page::PlanetSelection {
            let columns = self.planets.len().min(4) as f32;
            let column = (width / columns).min(110.0 * self.frame.scale);
            Bounds::new(
                left + (width - column * columns) / 2.0 + (index % 4) as f32 * column,
                top - (index / 4 + 1) as f32 * height,
                column,
                height,
            )
        } else {
            Bounds::new(left, top - (index + 1) as f32 * height, width, height)
        }
    }

    fn hit(&self) -> Option<usize> {
        if let Some(id) = self.frame.hits([(0, self.back_bounds(), true)]) {
            return Some(id);
        }
        if !self
            .pane()
            .contains(self.frame.pointer[0], self.frame.pointer[1])
        {
            return None;
        }
        let count = if self.page == Page::PlanetSelection {
            self.planets.len()
        } else {
            self.row_count()
        };
        self.frame
            .hits((0..count).map(|index| (index + 1, self.row(index), true)))
    }

    fn back(&mut self) {
        match self.page {
            Page::Data => self.shown = false,
            Page::Planet => self.page = Page::Data,
            Page::PlanetSelection => self.page = Page::Planet,
        }
        self.scroll = SettingsScroll::default();
    }

    fn activate(&mut self, id: usize, bundle: &Bundle, menus: &mut Menus) -> Option<GameDataCommand> {
        use GameDataCommand::*;
        if id == 0 {
            self.back();
            return None;
        }
        let index = id - 1;
        let (command, message) = match self.page {
            Page::Data => match index {
                0 => (ClearAll, "@settings.clearall.confirm".into()),
                1 => {
                    self.page = Page::Planet;
                    self.scroll = SettingsScroll::default();
                    return None;
                }
                2 => (ClearSaves, "@settings.clearsaves.confirm".into()),
                3 => (ClearResearch, "@settings.clearresearch.confirm".into()),
                4 => (ClearCampaign, "@settings.clearcampaignsaves.confirm".into()),
                5 => return Some(ExportData),
                6 => (ImportData, "@data.import.confirm".into()),
                7 if !self.mobile => return Some(OpenFolder),
                7 | 8 => return Some(ExportLogs),
                _ => unreachable!(),
            },
            Page::Planet => match index {
                0 => {
                    self.page = Page::PlanetSelection;
                    self.scroll = SettingsScroll::default();
                    return None;
                }
                1 => (
                    ClearPlanetResearch { planet: self.selected_planet.clone() },
                    bundle.format("settings.clearplanetresearch.confirm", &[&self.planet().localized_name]),
                ),
                2 => (
                    ClearPlanetCampaign { planet: self.selected_planet.clone() },
                    bundle.format("settings.clearplanetcampaignsaves.confirm", &[&self.planet().localized_name]),
                ),
                _ => unreachable!(),
            },
            Page::PlanetSelection => {
                self.selected_planet = self.planets[index].name.clone();
                self.back();
                return None;
            }
        };
        menus.confirm("@confirm", message, MenuCommand::GameData(command));
        None
    }

    pub fn input(&mut self, input: UiInput, bundle: &Bundle, menus: &mut Menus) -> Option<GameDataCommand> {
        if self.pending.is_some() {
            return None;
        }
        let pane = self.pane();
        let content = self.content_height();
        match input {
            UiInput::PointerMoved { x, y } => {
                if self.scroll.drag(self.frame.pointer, [x, y], pane, content, self.frame.scale) {
                    self.frame.pressed = None;
                }
                self.frame.pointer = [x, y];
            }
            UiInput::KeyEscape => self.back(),
            UiInput::PointerDown => {
                self.frame.pressed = if self.scroll.press(self.frame.pointer, pane, content, self.frame.scale) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.hit().filter(|id| Some(*id) == pressed) {
                    return self.activate(id, bundle, menus);
                }
            }
            UiInput::Scroll { amount } => self.scroll.wheel(amount, pane, content),
            _ => {}
        }
        None
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let f = &self.frame;
        f.background(list, bundle, styles, "@settings.data");
        if self.page == Page::PlanetSelection {
            let dialog = styles.get("defaultDialog");
            dialog.drawable("stageBackground").unwrap().draw(
                list, Bounds::new(0.0, 0.0, f.width, f.height), f.scale, 1.0,
            );
            dialog.drawable("background").unwrap().draw(list, self.selection_panel(), f.scale, 1.0);
        }
        list.push_clip(self.pane().rect());
        list.color = WHITE;
        list.nine_patch("button", self.table().rect(), f.scale);
        let mut menu_button = |index: usize, label: &str, icon: &str| {
            let b = self.row(index);
            list.cursor_hit(b.rect(), crate::ui::fonts::Cursor::Hand);
            let state = if f.pressed == Some(index + 1) {
                "down"
            } else if b.contains(f.pointer[0], f.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles.get("flatt").drawable(state).unwrap().draw(list, b, f.scale, 1.0);
            list.color = WHITE;
            let glyph = icon_code(icon).unwrap();
            let icon_size = assets.glyph_min_size(glyph, FontKind::Icon);
            let left = b.x + 4.0 * f.scale;
            let center_y = b.y + b.height / 2.0;
            crate::ui::icon_draw::centered(list, glyph, [left + icon_size / 2.0, center_y]);
            let width = b.width - 4.0 * f.scale - icon_size;
            list.text_wrapped(
                bundle.resolve(label),
                [left + icon_size + width / 2.0, center_y],
                width,
                f.scale,
                align::CENTER,
                FontKind::Default,
            );
        };
        match self.page {
            Page::Data => {
                for (index, (label, icon)) in [
                    ("@settings.cleardata", "trash"),
                    ("@settings.clearplanetdata", "trash"),
                    ("@settings.clearsaves", "trash"),
                    ("@settings.clearresearch", "trash"),
                    ("@settings.clearcampaignsaves", "trash"),
                    ("@data.export", "upload"),
                    ("@data.import", "download"),
                ].into_iter().enumerate() {
                    menu_button(index, label, icon);
                }
                if !self.mobile {
                    menu_button(7, "@data.openfolder", "folder");
                }
                menu_button(self.row_count() - 1, "@crash.export", "upload");
            }
            Page::Planet => {
                let planet = self.planet();
                let label = bundle.format(
                    "settings.planetselect",
                    &[&format!("[#{}]{}", planet.icon_color, planet.localized_name)],
                );
                menu_button(0, &label, "planet");
                menu_button(1, "@settings.clearplanetresearch", "trash");
                menu_button(2, "@settings.clearplanetcampaignsaves", "trash");
            }
            Page::PlanetSelection => {
                for (index, planet) in self.planets.iter().enumerate() {
                    let b = self.row(index);
                    list.cursor_hit(b.rect(), crate::ui::fonts::Cursor::Hand);
                    let state = if f.pressed == Some(index + 1) {
                        "down"
                    } else if self.selected_planet == planet.name {
                        "checked"
                    } else if b.contains(f.pointer[0], f.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    styles.get("flatTogglet").drawable(state).unwrap().draw(list, b, f.scale, 1.0);
                    list.color = WHITE;
                    list.text_wrapped(
                        &planet.localized_name,
                        [b.x + b.width / 2.0, b.y + b.height / 2.0],
                        b.width,
                        f.scale,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
        }
        list.pop_clip();
        self.scroll.draw(list, styles, self.pane(), self.content_height(), f.scale);
        draw_dialog_button(
            f, list, styles, bundle, metrics, assets, 0, self.back_bounds(), "@back", Some("left"),
        );
        list.reset();
    }
}
