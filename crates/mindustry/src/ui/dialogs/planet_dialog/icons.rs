// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java (sector.changeicon)
use super::super::{icon_select_dialog::DEFAULT_CONTENT_ICONS, schematic_tags::ACCESSIBLE_ICONS};
use super::{CampaignView, Hit, PlanetCommand, PlanetDialog};
use crate::{
    arc::scene::ui::scroll_pane::ScrollPane,
    ctype::{ContentType, ContentValue},
    graphics::{Pal, draw::DrawList},
    type_::SectorId,
    ui::{
        Styles,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        icon_draw::centered,
        menu_builder::MenuAssetSource,
    },
};

enum Icon {
    None,
    Symbol(&'static str),
    Content(ContentValue),
}
struct Cell {
    icon: Icon,
    column: usize,
    offset: f32,
}
pub(super) struct IconGrid {
    cells: Vec<Cell>,
    separators: Vec<f32>,
    pane: Bounds,
    left: f32,
    top: f32,
    width: f32,
    scale: f32,
    pub(super) scroll: ScrollPane,
    height: f32,
}

impl IconGrid {
    pub(super) fn new(view: &CampaignView<'_>, viewport: [f32; 2], scale: f32) -> Self {
        let mut cells = Vec::new();
        let mut push = |icon| {
            cells.push(Cell {
                icon,
                column: 0,
                offset: 0.0,
            })
        };
        push(Icon::None);
        for &name in ACCESSIBLE_ICONS {
            push(Icon::Symbol(name));
        }
        let mut push_content = |value: ContentValue| {
            if view.unlocked_local(&value) {
                push(Icon::Content(value));
            }
        };
        for item in &view.logic.world.items {
            if !item.is_hidden() {
                push_content(item.content_value());
            }
        }
        for liquid in &view.logic.world.liquids {
            if !liquid.is_hidden() {
                push_content(liquid.content_value());
            }
        }
        let visibility = view.logic.build_visibility();
        let advanced = view.logic.advanced_launch_pad_unlocked();
        for block in view.logic.world.blocks.active() {
            if !block.is_hidden(&view.logic.state.rules, Some(&visibility), advanced) {
                push_content(block.content_value());
            }
        }
        for unit in view.logic.units.unit_types.values() {
            if !unit.is_hidden() {
                push_content(unit.content_value());
            }
        }
        for status in &view.logic.units.status_effects {
            if !status.is_hidden() {
                push_content(status.content_value());
            }
        }
        let mut grid = Self {
            cells,
            separators: Vec::new(),
            pane: Bounds::default(),
            left: 0.0,
            top: 0.0,
            width: 0.0,
            scale,
            scroll: ScrollPane::default(),
            height: 0.0,
        };
        grid.resize(viewport, scale);
        grid
    }

    pub(super) fn resize(&mut self, [width, height]: [f32; 2], scale: f32) {
        self.scale = scale;
        self.pane = Bounds::new(0.0, 80.0 * scale, width, height - 80.0 * scale);
        let columns = (width / (52.0 * scale)).clamp(1.0, 20.0) as usize;
        self.width = columns as f32 * 48.0 * scale;
        self.separators.clear();
        let mut offset = 0.0;
        let mut cells = self.cells.iter_mut().peekable();
        for group in std::iter::once(None).chain(DEFAULT_CONTENT_ICONS.iter().copied().map(Some)) {
            if group.is_some() {
                self.separators.push(offset);
                offset += 3.0 * scale;
            }
            let mut col = 0;
            while let Some(cell) = cells.next_if(|cell| cell.icon.group() == group) {
                cell.column = col;
                cell.offset = offset;
                col += 1;
                if col == columns {
                    col = 0;
                    offset += 48.0 * scale;
                }
            }
            if col != 0 {
                offset += 48.0 * scale;
            }
        }
        self.height = offset;
    }

    pub(super) fn layout(&mut self, styles: &Styles, atlas: &impl MenuAssetSource) {
        self.scroll
            .set_style(styles.get("defaultPane"), atlas, self.scale);
        let width = self.width + 19.0 * self.scale;
        let widget = self.scroll.layout(self.pane, [width, self.height]);
        self.left = widget.x + (widget.width - width) / 2.0;
        self.top = widget.y + (widget.height + self.height) / 2.0;
    }

    fn bounds(&self, cell: &Cell) -> Bounds {
        let size = 48.0 * self.scale;
        Bounds::new(
            self.left + cell.column as f32 * size,
            self.top - cell.offset - size,
            size,
            size,
        )
    }
    pub(super) fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        if !self.scroll.area.contains(x, y) {
            return None;
        }
        self.cells
            .iter()
            .position(|cell| self.bounds(cell).contains(x, y))
            .map(Hit::IconEntry)
    }
    pub(super) fn select(self, index: usize, sector: SectorId) -> PlanetCommand {
        let (icon, content) = match &self.cells[index].icon {
            Icon::None => (None, None),
            Icon::Symbol(name) => (Some((*name).to_owned()), None),
            Icon::Content(value) => (None, Some(value.clone())),
        };
        PlanetCommand::SetSectorIcon {
            sector,
            icon,
            content,
        }
    }
}

impl Icon {
    fn group(&self) -> Option<ContentType> {
        match self {
            Self::None | Self::Symbol(_) => None,
            Self::Content(key) => Some(key.key().content_type),
        }
    }
}

impl PlanetDialog {
    pub(super) fn icon_back(&self) -> Bounds {
        Bounds::new(
            (self.viewport[0] - 210.0 * self.scale) / 2.0,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    pub(super) fn draw_icon_grid(
        &self,
        grid: &IconGrid,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let screen = Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]);
        let style = styles.get("defaultDialog");
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, screen, s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, screen, s, 1.0);
        let info = &view.sector(self.selected.unwrap()).info;
        list.push_clip(grid.scroll.area.rect());
        list.color = Pal::ACCENT;
        for offset in &grid.separators {
            list.rect(grid.left, grid.top - offset - 3.0 * s, grid.width, 3.0 * s);
        }
        for (index, cell) in grid.cells.iter().enumerate() {
            let bounds = grid.bounds(cell);
            let checked = match &cell.icon {
                Icon::None => info.icon.is_none() && info.content_icon.is_none(),
                Icon::Symbol(name) => info.icon.as_deref() == Some(*name),
                Icon::Content(value) => info.content_icon.as_ref() == Some(value),
            };
            let state = self.button_state(Hit::IconEntry(index), bounds, checked);
            styles
                .get("squareTogglei")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            let center = [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ];
            list.color = WHITE;
            match &cell.icon {
                Icon::None => centered(list, icon_code("none").unwrap(), center),
                Icon::Symbol(name) => centered(list, icon_code(name).unwrap(), center),
                Icon::Content(value) => {
                    let content = view.content(value);
                    self.draw_fitted_icon(list, content.ui_icon.as_ref().unwrap(), center, 32.0);
                }
            }
        }
        list.pop_clip();
        grid.scroll
            .draw_bars(list, styles.get("defaultPane"), s, WHITE);
        self.action_button(
            list,
            styles,
            metrics,
            Hit::Back,
            self.icon_back(),
            view.bundle.resolve("@back"),
            "left",
            "defaultt",
            true,
        );
    }
}
