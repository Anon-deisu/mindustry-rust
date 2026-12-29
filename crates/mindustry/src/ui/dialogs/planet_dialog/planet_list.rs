// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java
use super::{CampaignView, Hit, PlanetDialog, PlanetMode};
use crate::{
    ContentId,
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Styles,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        icon_draw::centered_font,
        menu_builder::MenuAssetSource,
    },
};

#[derive(Default)]
pub(super) struct PlanetList {
    pane: Bounds,
    rows: Vec<(ContentId, Bounds)>,
    rules: Option<Bounds>,
    scroll: f32,
    limit: f32,
    thumb: Bounds,
    drag: Option<(f32, f32, bool)>,
}

impl PlanetList {
    pub(super) fn contains(&self, [x, y]: [f32; 2]) -> bool {
        self.pane.contains(x, y)
    }

    pub(super) fn hit(&self, [x, y]: [f32; 2]) -> Option<Hit> {
        if self.rules.is_some_and(|bounds| bounds.contains(x, y)) {
            return Some(Hit::Rules);
        }
        if !self.pane.contains(x, y) || self.thumb.contains(x, y) {
            return None;
        }
        self.rows
            .iter()
            .find(|(_, bounds)| bounds.contains(x, y))
            .map(|(id, _)| Hit::Planet(*id))
    }

    pub(super) fn scroll(&mut self, amount: f32) {
        self.scroll = (self.scroll + amount).clamp(0.0, self.limit);
    }

    pub(super) fn press(&mut self, [x, y]: [f32; 2]) {
        if self.limit > 0.0 && self.pane.contains(x, y) {
            self.drag = Some((y, self.scroll, self.thumb.contains(x, y)));
        }
    }

    pub(super) fn drag(&mut self, y: f32, scale: f32) -> bool {
        let Some((initial, scroll, thumb)) = self.drag else {
            return false;
        };
        let delta = y - initial;
        if !thumb && delta.abs() < 4.0 * scale {
            return false;
        }
        let amount = if thumb {
            -delta * self.limit / (self.pane.height - self.thumb.height)
        } else {
            delta
        };
        self.scroll = (scroll + amount).clamp(0.0, self.limit);
        true
    }

    pub(super) fn release(&mut self) {
        self.drag = None;
    }
}

impl PlanetDialog {
    pub(super) fn draw_planet_list(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let all = &view.planets.all;
        let mut systems = Vec::new();
        let mut height = 0.0;
        let header_height = metrics.line_height(FontKind::Default, s) + 20.0 * s;
        for star in all.iter().filter(|star| star.id == star.solar_system) {
            let planets = all
                .iter()
                .filter(|planet| {
                    planet.solar_system == star.id && self.selectable_planet(planet, view)
                })
                .collect::<Vec<_>>();
            if planets.is_empty() {
                continue;
            }
            if !systems.is_empty() {
                height += header_height;
            }
            height += (8.0 + 40.0 * planets.len() as f32) * s;
            systems.push((star, planets));
        }
        let pane_height = height.min((self.viewport[1] - 116.0 * s).max(0.0));
        let pane = Bounds::new(0.0, self.viewport[1] - pane_height, 208.0 * s, pane_height);
        self.planet_list.pane = pane;
        self.planet_list.limit = height - pane.height;
        self.planet_list.scroll = self.planet_list.scroll.min(self.planet_list.limit);
        self.planet_list.rows.clear();
        let mut y = self.viewport[1] + self.planet_list.scroll;
        styles.drawables["black"].draw(list, pane, s, 1.0);
        list.push_clip(pane.rect());
        for (index, (star, planets)) in systems.into_iter().enumerate() {
            if index > 0 {
                list.color = WHITE;
                list.text(
                    &star.localized_name,
                    [10.0 * s, y - header_height / 2.0],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                y -= header_height;
            }
            let group_height = (8.0 + 40.0 * planets.len() as f32) * s;
            list.color = WHITE;
            list.nine_patch("pane", [0.0, y - group_height, pane.width, group_height], s);
            y -= 4.0 * s;
            for planet in planets {
                y -= 40.0 * s;
                let bounds = Bounds::new(4.0 * s, y, 200.0 * s, 40.0 * s);
                self.planet_list.rows.push((planet.id, bounds));
                let state = self.button_state(
                    Hit::Planet(planet.id),
                    bounds,
                    self.state.planet == planet.id,
                );
                styles
                    .get("flatTogglet")
                    .drawable(state)
                    .unwrap()
                    .draw_tinted(list, bounds, s, planet.icon_color, 1.0);
                let glyph = icon_code(&planet.icon)
                    .unwrap_or_else(|| icon_code("commandRallySmall").unwrap());
                let size = atlas.glyph_min_size(glyph, FontKind::Default);
                let left = bounds.x + 10.0 * s;
                let cy = y + bounds.height / 2.0;
                list.color = planet.icon_color;
                centered_font(list, glyph, FontKind::Default, [left + size / 2.0, cy]);
                list.text(
                    &planet.localized_name,
                    [left + size + 4.0 * s, cy],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
            y -= 4.0 * s;
        }
        list.pop_clip();
        self.planet_list.thumb = Bounds::default();
        if self.planet_list.limit > 0.0 {
            let knob = atlas.region("scroll-knob-vertical-thin");
            let width = knob.width * s;
            let thumb_height = pane.height * pane.height / height;
            let y = pane.y
                + (1.0 - self.planet_list.scroll / self.planet_list.limit)
                    * (pane.height - thumb_height);
            let thumb = Bounds::new(pane.width - width, y, width, thumb_height);
            self.planet_list.thumb = thumb;
            styles
                .get("smallPane")
                .drawable("vScrollKnob")
                .unwrap()
                .draw(list, thumb, s, 1.0);
        }
        let planet = &all[self.state.planet as usize];
        self.planet_list.rules = (planet.allow_campaign_rules
            && self.mode != PlanetMode::PlanetLaunch)
            .then(|| Bounds::new(0.0, pane.y - 52.0 * s, 208.0 * s, 40.0 * s));
        if let Some(bounds) = self.planet_list.rules {
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Rules,
                bounds,
                view.bundle.resolve("@campaign.difficulty"),
                "bookSmall",
                "defaultt",
                true,
            );
        }
    }
}
