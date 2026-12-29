// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java (updateSelected)
use super::{CampaignView, Hit, PlanetDialog, PlanetMode};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::tooltip::{Tooltip, TooltipTarget},
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::{Sector, SectorId},
    ui::{
        Styles,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{ContentIcons, icon_code},
        icon_draw::{centered, centered_font},
        menu_builder::MenuAssetSource,
    },
};

#[derive(Default)]
pub(super) struct SelectionPanel {
    key: Option<SectorId>,
    bounds: Bounds,
    buttons: Vec<(Hit, Bounds)>,
}

impl SelectionPanel {
    pub(super) fn contains(&self, key: Option<SectorId>, [x, y]: [f32; 2]) -> bool {
        key.is_some() && self.key == key && self.bounds.contains(x, y)
    }

    pub(super) fn hit(&self, key: Option<SectorId>, point: [f32; 2]) -> Option<Hit> {
        if !self.contains(key, point) {
            return None;
        }
        self.buttons
            .iter()
            .find(|(_, bounds)| bounds.contains(point[0], point[1]))
            .map(|(hit, _)| *hit)
    }
}

enum SelectionLine {
    Complete(String),
    Text(String),
    Requirement(String),
}

impl SelectionLine {
    fn text(&self) -> &str {
        match self {
            Self::Complete(text) | Self::Text(text) | Self::Requirement(text) => text,
        }
    }
}

impl PlanetDialog {
    fn selection_lines(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
        icons: &ContentIcons,
    ) -> Vec<SelectionLine> {
        use SelectionLine::{Complete, Requirement, Text};

        let mut lines = Vec::new();
        let planet = &view.planets.all[sector.planet as usize];
        let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
        if self.is_locked(sector, view) {
            lines.push(Complete(view.bundle.resolve("@complete").into()));
            let node = view.tree.get(preset.unwrap().tech_node.unwrap());
            lines.extend(
                node.objectives
                    .iter()
                    .filter(|objective| !objective.complete(view))
                    .map(|objective| Requirement(format!("> {}", objective.display(view, icons)))),
            );
        } else if !sector.has_base(&view.logic.state) {
            lines.push(Text(format!(
                "{} [accent]{}",
                view.bundle.resolve("@sectors.threat"),
                sector.display_threat(preset, |key| view
                    .bundle
                    .resolve(&format!("@{key}"))
                    .to_owned())
            )));
        }
        if sector.is_attacked(&view.logic.state, view.logic.network_client) {
            lines.push(Text(view.bundle.resolve("@sectors.underattack").into()));
        } else if sector.has_base(&view.logic.state)
            && planet.campaign_rules.sector_invasion
            && sector.near().iter().any(|key| {
                let other = view.sector(*key);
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

    pub(super) fn draw_selection_panel(
        &mut self,
        list: &mut DrawList,
        key: SectorId,
        view: &CampaignView<'_>,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        icons: &ContentIcons,
        metrics: &impl TextMetrics,
    ) {
        let first = list.commands.len();
        let sector = view.sector(key);
        let s = self.scale;
        let base = sector.has_base(&view.logic.state);
        let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
        let can_rename = preset.is_none_or(|preset| !preset.require_unlock);
        let play = (base && self.mode == PlanetMode::Look)
            || self.can_select(sector, view)
            || preset.is_some_and(|preset| preset.always_unlocked)
            || self.debug_select;
        let submission = play
            && self.show_sector_submissions
            && view.presets.submissions.get_sector_thread(sector).is_some();
        let locked = self.is_locked(sector, view);
        let no_launcher = play && self.has_no_candidate(sector, view);
        let play_label = view.bundle.resolve(if self.mode == PlanetMode::Select {
            "@sectors.select"
        } else if sector.is_being_played(&view.logic.state, view.logic.network_client) {
            "@sectors.resume"
        } else if base {
            "@sectors.go"
        } else if locked {
            "@locked"
        } else if no_launcher {
            "@sectors.nolaunchcandidate"
        } else {
            "@sectors.launch"
        });
        let stats_label = view.bundle.resolve("@stats");
        let resources = sector.has_save() && !sector.info.resources.is_empty();
        let resources_label = view.bundle.resolve("@sectors.resources");
        let mut name = self.name(key, view);
        if self.debug_select && (sector.info.name.is_some() || sector.preset.is_some()) {
            name.push_str(&format!(" [lightgray]({})", sector.id));
        }
        let text_width = |text: &str| metrics.width(text, FontKind::Default, s);
        let text_height = metrics.line_height(FontKind::Default, s);
        let title_width = text_width(&name) + if can_rename { 87.0 * s } else { 43.0 * s };
        let mut width = title_width;
        let mut height = 49.0 * s;
        let cancel = icon_code("cancel").unwrap();
        let cancel_size = atlas.glyph_min_size(cancel, FontKind::Icon);
        let lines = self.selection_lines(sector, view, icons);
        let line_height = |line: &SelectionLine| {
            if matches!(line, SelectionLine::Requirement(_)) {
                text_height.max(cancel_size)
            } else {
                text_height
            }
        };
        let mut requirements_width = 0.0f32;
        for line in &lines {
            let mut w = text_width(line.text());
            if matches!(line, SelectionLine::Requirement(_)) {
                w += cancel_size + 3.0 * s;
            }
            if !matches!(line, SelectionLine::Text(_)) {
                requirements_width = requirements_width.max(w);
            }
            width = width.max(w);
            height += line_height(line);
        }
        if resources {
            width = width.max(
                text_width(resources_label)
                    + (14.0 + sector.info.resources.len() as f32 * 27.0) * s,
            );
            height += text_height.max(24.0 * s);
        }
        if base {
            width = width.max(text_width(stats_label) + 52.0 * s);
            height += 40.0 * s;
        }
        if submission {
            width =
                width.max(text_width(view.bundle.resolve("@sectors.viewsubmission")) + 52.0 * s);
            height += 56.0 * s;
        }
        if play {
            width = width.max(170.0 * s).max(text_width(play_label) + 52.0 * s);
            height += 58.0 * s;
        }
        let portrait = self.viewport[1] > self.viewport[0];
        width = width.max(if portrait { 408.0 * s } else { 230.0 * s });
        let center = self.viewport[0] / 2.0;
        let bottom = if portrait { 58.0 * s } else { 0.0 };
        let panel = Bounds::new(center - width / 2.0, bottom, width, height);
        self.selection.key = Some(key);
        self.selection.bounds = panel;
        self.selection.buttons.clear();
        styles.drawables["black6"].draw(list, panel, s, 1.0);
        let mut y = bottom + height - 40.0 * s;
        let title_left = center - title_width / 2.0;
        list.color = Pal::ACCENT;
        list.text(
            name,
            [title_left + 3.0 * s, y + 20.0 * s],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.rect(
            panel.x + 3.0 * s,
            y - 6.0 * s,
            panel.width - 6.0 * s,
            3.0 * s,
        );
        let icon = Bounds::new(title_left + title_width - 40.0 * s, y, 40.0 * s, 40.0 * s);
        if can_rename {
            let rename = Bounds::new(icon.x - 40.0 * s, y, 40.0 * s, 40.0 * s);
            self.selection.buttons.push((Hit::Rename, rename));
            styles
                .get("clearNonei")
                .drawable(self.button_state(Hit::Rename, rename, false))
                .unwrap()
                .draw(list, rename, s, 1.0);
            list.color = WHITE;
            centered_font(
                list,
                icon_code("pencilSmall").unwrap(),
                FontKind::Default,
                [rename.x + 20.0 * s, y + 20.0 * s],
            );
        }
        self.selection.buttons.push((Hit::Icon, icon));
        styles
            .get("clearNonei")
            .drawable(self.button_state(Hit::Icon, icon, false))
            .unwrap()
            .draw(list, icon, s, 1.0);
        self.icon_tooltip
            .get_or_insert_with(|| TooltipTarget {
                tooltip: Tooltip::new(view.bundle.resolve("@sector.changeicon")),
                bounds: icon,
            })
            .bounds = icon;
        let center_icon = [icon.x + 20.0 * s, y + 20.0 * s];
        list.color = WHITE;
        if let Some(content) = &sector.info.content_icon {
            self.draw_fitted_icon(
                list,
                view.content(content).ui_icon.as_ref().unwrap(),
                center_icon,
                24.0,
            );
        } else {
            let glyph = sector
                .info
                .icon
                .as_deref()
                .and_then(icon_code)
                .unwrap_or_else(|| icon_code("noneSmall").unwrap());
            centered_font(list, glyph, FontKind::Default, center_icon);
        }
        y -= 9.0 * s;
        for line in lines {
            let h = line_height(&line);
            let cy = y - h / 2.0;
            y -= h;
            list.color = WHITE;
            match line {
                SelectionLine::Text(text) => {
                    list.text(text, [center, cy], s, 0.0, align::CENTER, FontKind::Default)
                }
                SelectionLine::Complete(text) => list.text(
                    text,
                    [center - requirements_width / 2.0, cy],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                ),
                SelectionLine::Requirement(text) => {
                    list.color = Color::LIGHT_GRAY;
                    list.text(
                        text,
                        [center - requirements_width / 2.0, cy],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.color = Color::SCARLET;
                    centered(
                        list,
                        cancel,
                        [center + (requirements_width - cancel_size) / 2.0, cy],
                    );
                }
            }
        }
        if resources {
            let cy = y - text_height.max(24.0 * s) / 2.0;
            list.color = WHITE;
            list.text(
                resources_label,
                [panel.x + 10.0 * s, cy],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            self.draw_resources(
                list,
                sector,
                view,
                panel.x + 14.0 * s + text_width(resources_label),
                cy,
            );
        }

        let mut y = bottom;
        if play {
            let bounds = Bounds::new(panel.x, y, width, 54.0 * s);
            let enabled = !locked && !no_launcher;
            if enabled {
                self.selection.buttons.push((Hit::Play, bounds));
            }
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Play,
                bounds,
                play_label,
                if locked { "lock" } else { "play" },
                "defaultt",
                enabled,
            );
            y += 58.0 * s;
        }
        if submission {
            let bounds = Bounds::new(panel.x, y, width, 54.0 * s);
            self.selection.buttons.push((Hit::Submission, bounds));
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Submission,
                bounds,
                view.bundle.resolve("@sectors.viewsubmission"),
                "link",
                "defaultt",
                true,
            );
            y += 56.0 * s;
        }
        if base {
            let bounds = Bounds::new(panel.x, y, width, 40.0 * s);
            self.selection.buttons.push((Hit::Stats, bounds));
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Stats,
                bounds,
                stats_label,
                "info",
                "cleart",
                true,
            );
        }
        for command in &mut list.commands[first..] {
            command.color.a *= self.panel_alpha;
        }
    }
}
