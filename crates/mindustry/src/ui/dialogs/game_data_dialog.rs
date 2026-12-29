// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
//! Game-data, planet-data, and confirmation dialogs. Storage mutations are dispatched only after
//! confirmation; the native owner reports completion before the UI leaves its pending state.

use super::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll};
use crate::{
    arc::graphics::Color,
    content::Planets,
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE, rgba},
        fonts::icon_code,
    },
};

const MODAL_CANCEL: usize = usize::MAX - 1;
const MODAL_ACCEPT: usize = usize::MAX;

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

#[derive(Clone, Debug)]
struct Confirmation {
    command: GameDataCommand,
    message: &'static str,
    planet_name: Option<String>,
}

pub struct GameDataDialog {
    pub shown: bool,
    pub mobile: bool,
    pub planets: Vec<GameDataPlanet>,
    pub selected_planet: String,
    pub pending: Option<GameDataCommand>,
    frame: DialogFrame,
    page: Page,
    confirmation: Option<Confirmation>,
    message: Option<String>,
    message_is_error: bool,
    scroll: SettingsScroll,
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
            confirmation: None,
            message: None,
            message_is_error: false,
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
        self.confirmation = None;
        self.message = None;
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

    pub fn operation_failed(&mut self, error: String) {
        self.pending = None;
        self.message = Some(error);
        self.message_is_error = true;
    }

    pub fn operation_cancelled(&mut self) {
        self.pending = None;
    }

    pub fn operation_information(&mut self, message: impl Into<String>) {
        self.pending = None;
        self.message = Some(message.into());
        self.message_is_error = false;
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
        let width = ((280.0 + bar) * f.scale).min(f.width);
        Bounds::new(
            (f.width - width) / 2.0,
            82.0 * f.scale,
            width,
            height,
        )
    }

    fn selection_panel(&self) -> Bounds {
        self.frame
            .center(468.0, self.planets.len().div_ceil(4) as f32 * 49.0 + 92.0)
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
            self.frame.footer(0, 1)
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
            49.0
        } else {
            60.0
        }) * self.frame.scale
    }

    fn content_height(&self) -> f32 {
        self.row_count() as f32 * self.row_height()
    }

    fn row(&self, index: usize) -> Bounds {
        let p = self.pane();
        let height = self.row_height();
        let total = self.content_height();
        let width = SettingsScroll::content_width(p, total, self.frame.scale);
        let top = p.y + p.height - (p.height - total).max(0.0) / 2.0 + self.scroll.offset(p, total);
        if self.page == Page::PlanetSelection {
            let column = (width / 4.0).min(110.0 * self.frame.scale);
            Bounds::new(
                p.x + (width - column * self.planets.len().min(4) as f32) / 2.0 + (index % 4) as f32 * column,
                top - (index / 4 + 1) as f32 * height,
                column,
                45.0 * self.frame.scale,
            )
        } else {
            Bounds::new(p.x, top - (index + 1) as f32 * height, width, height)
        }
    }

    fn modal(&self) -> Bounds {
        self.frame
            .center(if self.mobile { 440.0 } else { 540.0 }, 330.0)
    }

    fn modal_button(&self, index: usize, count: usize) -> Bounds {
        let p = self.modal();
        let w = (200.0 * self.frame.scale).min((p.width - 24.0 * self.frame.scale) / count as f32);
        Bounds::new(
            p.x + (p.width - w * count as f32) / 2.0 + index as f32 * w,
            p.y + 8.0 * self.frame.scale,
            w - 4.0 * self.frame.scale,
            54.0 * self.frame.scale,
        )
    }

    fn hit(&self) -> Option<usize> {
        if self.pending.is_some() {
            return None;
        }
        if self.message.is_some() {
            return self
                .frame
                .hits([(MODAL_ACCEPT, self.modal_button(0, 1), true)]);
        }
        if self.confirmation.is_some() {
            return self.frame.hits([
                (MODAL_CANCEL, self.modal_button(0, 2), true),
                (MODAL_ACCEPT, self.modal_button(1, 2), true),
            ]);
        }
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

    fn confirm(
        &mut self,
        command: GameDataCommand,
        message: &'static str,
        planet_name: Option<String>,
    ) {
        self.confirmation = Some(Confirmation {
            command,
            message,
            planet_name,
        });
    }

    fn dispatch(&mut self, command: GameDataCommand) -> Vec<GameDataCommand> {
        self.pending = Some(command.clone());
        vec![command]
    }

    fn back(&mut self) {
        if self.message.take().is_some() || self.confirmation.take().is_some() {
            return;
        }
        match self.page {
            Page::Data => self.shown = false,
            Page::Planet => self.page = Page::Data,
            Page::PlanetSelection => self.page = Page::Planet,
        }
        self.scroll = SettingsScroll::default();
    }

    fn activate(&mut self, id: usize) -> Vec<GameDataCommand> {
        if id == 0 || id == MODAL_CANCEL {
            self.back();
            return Vec::new();
        }
        if id == MODAL_ACCEPT {
            if self.message.take().is_some() {
                return Vec::new();
            }
            let confirmation = self.confirmation.take().unwrap();
            return self.dispatch(confirmation.command);
        }
        let index = id - 1;
        match self.page {
            Page::Data => match index {
                0 => self.confirm(
                    GameDataCommand::ClearAll,
                    "@settings.clearall.confirm",
                    None,
                ),
                1 => {
                    self.page = Page::Planet;
                    self.scroll = SettingsScroll::default();
                }
                2 => self.confirm(
                    GameDataCommand::ClearSaves,
                    "@settings.clearsaves.confirm",
                    None,
                ),
                3 => self.confirm(
                    GameDataCommand::ClearResearch,
                    "@settings.clearresearch.confirm",
                    None,
                ),
                4 => self.confirm(
                    GameDataCommand::ClearCampaign,
                    "@settings.clearcampaignsaves.confirm",
                    None,
                ),
                5 => return self.dispatch(GameDataCommand::ExportData),
                6 => self.confirm(GameDataCommand::ImportData, "@data.import.confirm", None),
                7 if !self.mobile => return self.dispatch(GameDataCommand::OpenFolder),
                7 | 8 => return self.dispatch(GameDataCommand::ExportLogs),
                _ => unreachable!(),
            },
            Page::Planet => match index {
                0 => {
                    self.page = Page::PlanetSelection;
                    self.scroll = SettingsScroll::default();
                }
                1 => self.confirm(
                    GameDataCommand::ClearPlanetResearch {
                        planet: self.selected_planet.clone(),
                    },
                    "settings.clearplanetresearch.confirm",
                    Some(self.planet().localized_name.clone()),
                ),
                2 => self.confirm(
                    GameDataCommand::ClearPlanetCampaign {
                        planet: self.selected_planet.clone(),
                    },
                    "settings.clearplanetcampaignsaves.confirm",
                    Some(self.planet().localized_name.clone()),
                ),
                _ => unreachable!(),
            },
            Page::PlanetSelection => {
                self.selected_planet = self.planets[index].name.clone();
                self.page = Page::Planet;
                self.scroll = SettingsScroll::default();
            }
        }
        Vec::new()
    }

    pub fn input(&mut self, input: UiInput) -> Vec<GameDataCommand> {
        let active = self.pending.is_none() && self.confirmation.is_none() && self.message.is_none();
        let pane = self.pane();
        let content = self.content_height();
        match input {
            UiInput::PointerMoved { x, y } => {
                if active && self.scroll.drag(self.frame.pointer, [x, y], pane, content, self.frame.scale) {
                    self.frame.pressed = None;
                }
                self.frame.pointer = [x, y];
            }
            UiInput::KeyEscape if self.pending.is_none() => self.back(),
            UiInput::KeyEnter
                if self.pending.is_none()
                    && (self.confirmation.is_some() || self.message.is_some()) =>
            {
                return self.activate(MODAL_ACCEPT);
            }
            UiInput::PointerDown => {
                self.frame.pressed = if active && self.scroll.press(self.frame.pointer, pane, content, self.frame.scale) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.frame.pressed.take();
                if let Some(id) = self.hit().filter(|id| Some(*id) == pressed) {
                    return self.activate(id);
                }
            }
            UiInput::Scroll { amount } if active => self.scroll.wheel(amount, pane, content),
            _ => {}
        }
        Vec::new()
    }

    fn menu_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        index: usize,
        label: &str,
        icon: &str,
    ) {
        let b = self.row(index);
        let state = if self.frame.pressed == Some(index + 1) {
            "down"
        } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("flatt")
            .drawable(state)
            .unwrap()
            .draw(list, b, self.frame.scale, 1.0);
        list.color = if self.pending.is_none() {
            WHITE
        } else {
            rgba(0x808080ff)
        };
        crate::ui::icon_draw::centered(
            list,
            icon_code(icon).unwrap(),
            [b.x + 24.0 * self.frame.scale, b.y + b.height / 2.0],
        );
        list.text_wrapped(
            bundle.resolve(label),
            [b.x + 48.0 * self.frame.scale, b.y + b.height / 2.0],
            b.width - 52.0 * self.frame.scale,
            self.frame.scale,
            align::LEFT,
            FontKind::Default,
        );
    }

    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let f = &self.frame;
        f.background(list, bundle, styles, "@settings.data");
        if self.page == Page::PlanetSelection {
            styles
                .get("defaultDialog")
                .drawable("stageBackground")
                .unwrap()
                .draw(list, Bounds::new(0.0, 0.0, f.width, f.height), f.scale, 1.0);
            styles
                .get("defaultDialog")
                .drawable("background")
                .unwrap()
                .draw(list, self.selection_panel(), f.scale, 1.0);
        }
        list.push_clip(self.pane().rect());
        match self.page {
            Page::Data => {
                let mut entries = vec![
                    ("@settings.cleardata", "trash"),
                    ("@settings.clearplanetdata", "trash"),
                    ("@settings.clearsaves", "trash"),
                    ("@settings.clearresearch", "trash"),
                    ("@settings.clearcampaignsaves", "trash"),
                    ("@data.export", "upload"),
                    ("@data.import", "download"),
                ];
                if !self.mobile {
                    entries.push(("@data.openfolder", "folder"));
                }
                entries.push(("@crash.export", "upload"));
                for (index, (label, icon)) in entries.iter().enumerate() {
                    self.menu_button(list, bundle, styles, index, label, icon);
                }
            }
            Page::Planet => {
                let planet = self.planet();
                let label = bundle.format(
                    "settings.planetselect",
                    &[&format!(
                        "[#{}]{}",
                        planet.icon_color, planet.localized_name
                    )],
                );
                self.menu_button(list, bundle, styles, 0, &label, "planet");
                self.menu_button(
                    list,
                    bundle,
                    styles,
                    1,
                    "@settings.clearplanetresearch",
                    "trash",
                );
                self.menu_button(
                    list,
                    bundle,
                    styles,
                    2,
                    "@settings.clearplanetcampaignsaves",
                    "trash",
                );
            }
            Page::PlanetSelection => {
                for (index, planet) in self.planets.iter().enumerate() {
                    let b = self.row(index);
                    let state = if f.pressed == Some(index + 1) {
                        "down"
                    } else if self.selected_planet == planet.name {
                        "checked"
                    } else if b.contains(f.pointer[0], f.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    };
                    styles
                        .get("flatTogglet")
                        .drawable(state)
                        .unwrap()
                        .draw(list, b, f.scale, 1.0);
                    list.color = WHITE;
                    list.text(
                        &planet.localized_name,
                        [b.x + b.width / 2.0, b.y + b.height / 2.0],
                        f.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
        }
        list.pop_clip();
        self.scroll.draw(list, styles, self.pane(), self.content_height(), f.scale);
        f.button(
            list,
            bundle,
            styles,
            0,
            self.back_bounds(),
            "@back",
            self.pending.is_none(),
        );
        if self.confirmation.is_some() || self.message.is_some() {
            styles
                .get("defaultDialog")
                .drawable("stageBackground")
                .unwrap()
                .draw(list, Bounds::new(0.0, 0.0, f.width, f.height), f.scale, 1.0);
            let p = self.modal();
            styles
                .get("defaultDialog")
                .drawable("background")
                .unwrap()
                .draw(list, p, f.scale, 1.0);
            list.color = rgba(0xffd37fff);
            list.text(
                bundle.resolve(if self.confirmation.is_some() {
                    "@confirm"
                } else if self.message_is_error {
                    "@error.title"
                } else {
                    ""
                }),
                [p.x + p.width / 2.0, p.y + p.height - 28.0 * f.scale],
                f.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let text = if let Some(confirm) = &self.confirmation {
                if let Some(name) = &confirm.planet_name {
                    bundle.format(confirm.message, &[name])
                } else {
                    bundle.resolve(confirm.message).into()
                }
            } else {
                bundle.resolve(self.message.as_ref().unwrap()).into()
            };
            list.color = WHITE;
            list.text_wrapped(
                &text,
                [p.x + p.width / 2.0, p.y + p.height / 2.0],
                p.width - 40.0 * f.scale,
                f.scale,
                align::CENTER,
                FontKind::Default,
            );
            if self.confirmation.is_some() {
                f.button(
                    list,
                    bundle,
                    styles,
                    MODAL_CANCEL,
                    self.modal_button(0, 2),
                    "@cancel",
                    true,
                );
                f.button(
                    list,
                    bundle,
                    styles,
                    MODAL_ACCEPT,
                    self.modal_button(1, 2),
                    "@ok",
                    true,
                );
            } else {
                f.button(
                    list,
                    bundle,
                    styles,
                    MODAL_ACCEPT,
                    self.modal_button(0, 1),
                    "@ok",
                    true,
                );
            }
        }
        list.reset();
    }
}
