// Source: core/src/mindustry/editor/MapLocalesDialog.java (addIconDialog, iconsTable)
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java (Iconc.codes)
use crate::{
    arc::{
        scene::ui::tooltip::{Tooltip, TooltipTarget},
        structs::ObjectMap,
    },
    ctype::ContentType,
    game::Team,
    graphics::{
        Pal,
        draw::{DrawList, RegionSource, TextureRegion},
    },
    ui::{
        Bundle,
        dialogs::{database_context::DatabaseContext, settings_menu_dialog::SettingsScroll},
        element::{Bounds, WHITE},
        fonts::ContentIcons,
        icon_draw,
    },
};

pub use crate::ui::fonts::ICON_CODES as CODES;

struct Icon {
    value: String,
    region: Option<TextureRegion>,
    tooltip: Tooltip,
}

#[derive(Default)]
pub struct MapLocaleIcons {
    entries: Vec<Icon>,
    groups: Vec<std::ops::Range<usize>>,
    cells: Vec<(usize, usize, f32)>,
    separators: Vec<f32>,
    cols: usize,
    height: f32,
}

impl MapLocaleIcons {
    pub fn load(
        &mut self,
        context: &DatabaseContext<'_>,
        regions: &impl RegionSource,
        glyphs: &ContentIcons,
        bundle: &Bundle,
    ) {
        self.entries.clear();
        self.groups.clear();
        // Arc ObjectIntMap and ObjectMap use the same placement and slot iteration.
        for (name, glyph) in ObjectMap::of(CODES.iter().copied()).iter() {
            self.entries.push(Icon {
                value: glyph.unwrap().to_string(),
                region: None,
                tooltip: Tooltip::new(*name),
            });
        }
        self.groups.push(0..self.entries.len());
        let keys = context.keys();
        for kind in [
            ContentType::Item,
            ContentType::Block,
            ContentType::Liquid,
            ContentType::Status,
            ContentType::Unit,
        ] {
            let start = self.entries.len();
            for &key in keys.iter().filter(|key| key.content_type == kind) {
                let content = context.content(key);
                if let Some(region) = content
                    .ui_icon
                    .as_ref()
                    .filter(|region| regions.is_found(region))
                {
                    self.entries.push(Icon {
                        value: glyphs.unicode(&content.name).unwrap_or('\0').to_string(),
                        region: Some(region.clone()),
                        tooltip: Tooltip::new(&content.localized_name),
                    });
                }
            }
            self.groups.push(start..self.entries.len());
        }
        let start = self.entries.len();
        for team in Team::base_teams() {
            let name = format!("team-{}", team.name);
            if regions.has_region(&name) {
                self.entries.push(Icon {
                    value: team.emoji().to_string(),
                    region: Some(regions.region(&name)),
                    tooltip: Tooltip::new(team.localized(bundle)),
                });
            }
        }
        self.groups.push(start..self.entries.len());
    }

    pub(super) fn rebuild(&mut self, search: &str, width: f32, scale: f32) {
        let query = search.replace(' ', "").to_lowercase();
        self.cols = ((width / (52.0 * scale)) as usize).clamp(1, 20);
        self.cells.clear();
        self.separators.clear();
        self.height = 0.0;
        for (group, indices) in self.groups.iter().enumerate() {
            let mut count = 0;
            for index in indices.clone() {
                let name = self.entries[index].tooltip.text();
                let comparison = if group == 0 || group == self.groups.len() - 1 {
                    name.to_lowercase()
                } else {
                    name.replace(' ', "").to_lowercase()
                };
                if !comparison.contains(&query) {
                    continue;
                }
                if count == 0 {
                    self.separators.push(self.height);
                    self.height += 3.0 * scale;
                }
                let column = count % self.cols;
                if column == 0 {
                    self.height += 48.0 * scale;
                }
                self.cells.push((index, column, self.height));
                count += 1;
            }
        }
    }

    pub(super) fn height(&self) -> f32 {
        self.height
    }

    pub(super) fn value(&self, index: usize) -> &str {
        &self.entries[index].value
    }

    fn origin(&self, pane: Bounds, scroll: &SettingsScroll, s: f32) -> [f32; 2] {
        let width = SettingsScroll::content_width(pane, self.height, s);
        let left = pane.x + (width - (self.cols as f32 * 48.0 + 31.0) * s) / 2.0 + 12.0 * s;
        let top = pane.y + pane.height + scroll.offset(pane, self.height);
        [left, top]
    }

    pub(super) fn buttons(
        &self,
        pane: Bounds,
        scroll: &SettingsScroll,
        s: f32,
    ) -> impl Iterator<Item = (usize, Bounds)> {
        let [x, y] = self.origin(pane, scroll, s);
        let cell = 48.0 * s;
        self.cells.iter().filter_map(move |&(index, col, offset)| {
            let bottom = y - offset;
            (bottom < pane.y + pane.height && bottom + cell > pane.y).then_some((
                index,
                Bounds::new(x + col as f32 * cell, bottom, cell, cell),
            ))
        })
    }

    pub(super) fn tooltip_targets(
        &self,
        pane: Bounds,
        scroll: &SettingsScroll,
        s: f32,
    ) -> Vec<TooltipTarget> {
        self.buttons(pane, scroll, s)
            .map(|(index, mut bounds)| {
                let top = (bounds.y + bounds.height).min(pane.y + pane.height);
                bounds.y = bounds.y.max(pane.y);
                bounds.height = top - bounds.y;
                TooltipTarget {
                    tooltip: self.entries[index].tooltip.clone(),
                    bounds,
                }
            })
            .collect()
    }

    pub(super) fn draw_separators(
        &self,
        list: &mut DrawList,
        pane: Bounds,
        scroll: &SettingsScroll,
        s: f32,
    ) {
        let [x, y] = self.origin(pane, scroll, s);
        list.color = Pal::ACCENT;
        for offset in &self.separators {
            list.rect(
                x,
                y - offset - 3.0 * s,
                self.cols as f32 * 48.0 * s,
                3.0 * s,
            );
        }
    }

    pub(super) fn draw(&self, list: &mut DrawList, index: usize, bounds: Bounds, s: f32) {
        let icon = &self.entries[index];
        let cx = bounds.x + bounds.width / 2.0;
        let cy = bounds.y + bounds.height / 2.0;
        list.color = WHITE;
        if let Some(region) = &icon.region {
            let fit = 32.0 * s / region.width.max(region.height);
            list.sprite(
                &region.name,
                cx,
                cy,
                region.width * fit,
                region.height * fit,
                0.0,
            );
        } else {
            icon_draw::centered(list, icon.value.chars().next().unwrap(), [cx, cy]);
        }
    }
}
