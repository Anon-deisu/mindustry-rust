// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java (displayItems, showStats)
use super::{CampaignView, Hit, PlanetDialog};
use crate::{
    ContentId,
    game::{Saves, SectorInfo},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::{Sector, SectorId},
    ui::{
        Styles,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{ContentIcons, icon_code},
        format::{format_amount, format_icons},
    },
};

enum StatsRow {
    Label {
        text: String,
        inset: bool,
    },
    Resources,
    Items {
        columns: usize,
        values: Vec<(ContentId, String)>,
    },
}

impl StatsRow {
    fn label(text: impl Into<String>) -> Self {
        Self::Label {
            text: text.into(),
            inset: false,
        }
    }

    fn height(&self, metrics: &impl TextMetrics, width: f32, scale: f32) -> f32 {
        let height = match self {
            Self::Label { text, inset } => metrics.wrapped_height(
                text,
                FontKind::Default,
                scale,
                width - if *inset { 10.0 * scale } else { 0.0 },
            ),
            Self::Resources => 24.0 * scale,
            Self::Items { columns, values } => {
                values.len().div_ceil(*columns) as f32 * 32.0 * scale
            }
        };
        height + 5.0 * scale
    }
}

impl PlanetDialog {
    pub(super) fn stats_back(&self, has_base: bool) -> Bounds {
        let mut button = self.popup_button(false);
        if !has_base {
            button.x = (self.viewport[0] - button.width) / 2.0;
        }
        button
    }

    fn stats_rows(
        &self,
        sector: &Sector,
        view: &CampaignView<'_>,
        saves: &Saves,
        icons: &ContentIcons,
    ) -> Vec<StatsRow> {
        let mut rows = Vec::new();
        let bundle = view.bundle;
        let state = &view.logic.state;
        let has_base = sector.has_base(state);
        let preset = sector.preset.map(|id| &view.presets.all[id as usize]);
        if let Some(description) = preset
            .filter(|preset| preset.description.is_some())
            .and_then(|preset| {
                preset.display_description(|name| bundle.format("mod.display", &[name]))
            })
        {
            rows.push(StatsRow::label(description));
        }
        let slot = saves.slot(sector.save.unwrap());
        let play_time = slot.play_time(
            saves.get_current().map(|slot| slot.id),
            saves.get_total_playtime(),
        );
        rows.push(StatsRow::label(format!(
            "{} [accent]{play_time}",
            bundle.resolve("@sectors.time"),
        )));
        if sector.info.attempts > 0 {
            rows.push(StatsRow::label(format!(
                "{} [accent]{}",
                bundle.resolve("@sectors.attempts"),
                sector.info.attempts,
            )));
        }
        if sector.info.waves && has_base {
            rows.push(StatsRow::label(format!(
                "{} [accent]{}",
                bundle.resolve("@sectors.wave"),
                sector.info.wave,
            )));
        }
        if sector.is_attacked(state, view.logic.network_client) || !has_base {
            rows.push(StatsRow::label(format!(
                "{} [accent]{}",
                bundle.resolve("@sectors.threat"),
                sector.display_threat(preset, |key| bundle.resolve(&format!("@{key}")).to_owned()),
            )));
        }
        if !sector.info.resources.is_empty() {
            rows.push(StatsRow::label(bundle.resolve("@sectors.resources")));
            rows.push(StatsRow::Resources);
        }
        if sector.is_frozen(state, view.logic.network_client) {
            rows.push(StatsRow::label(format_icons(
                bundle.resolve("@sector.lockdown"),
                icons,
            )));
        }

        let route = |other: &Sector| StatsRow::Label {
            text: format!(
                "{} {}",
                icon_code("rightOpen").unwrap(),
                self.name_with_icon(other, view, icons),
            ),
            inset: true,
        };
        for (name, stats) in [
            ("@sectors.production", &sector.info.production),
            ("@sectors.export", &sector.info.export),
            ("@sectors.import", &sector.info.imports),
        ] {
            if name == "@sectors.import" && !has_base {
                continue;
            }
            let values: Vec<_> = view
                .logic
                .world
                .items
                .iter()
                .filter_map(|item| {
                    let total = (stats.get(&item.id)?.mean * 60.0) as i32;
                    (total > 1).then(|| {
                        let amount = format_amount(total as i64, bundle);
                        (
                            item.id,
                            format!("{amount} {}", bundle.resolve("@unit.perminute")),
                        )
                    })
                })
                .collect();
            if values.is_empty() {
                continue;
            }
            rows.push(StatsRow::label(bundle.resolve(name)));
            if name == "@sectors.export" {
                if let Some(other) = sector
                    .info
                    .destination
                    .map(|key| view.sector(key))
                    .filter(|sector| sector.has_base(state))
                {
                    rows.push(route(other));
                }
            } else if name == "@sectors.import" {
                let planet = &view.planets.all[sector.planet as usize];
                for other in SectorInfo::import_sources(sector.key, planet, state) {
                    rows.push(route(other));
                }
            }
            rows.push(StatsRow::Items { columns: 3, values });
        }
        if has_base {
            let items = view.sector_items(sector);
            if items.total > 0 {
                rows.push(StatsRow::label(bundle.resolve("@sectors.stored")));
                rows.push(StatsRow::Items {
                    columns: 4,
                    values: (&items)
                        .into_iter()
                        .map(|stack| {
                            (
                                stack.item,
                                format_amount(stack.amount.max(0) as i64, bundle),
                            )
                        })
                        .collect(),
                });
            }
        }
        rows
    }

    pub(super) fn draw_stats(
        &mut self,
        list: &mut DrawList,
        key: SectorId,
        view: &CampaignView<'_>,
        saves: &Saves,
        styles: &Styles,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
    ) {
        let sector = view.sector(key);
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
        list.color = Pal::ACCENT;
        list.text(
            self.name(key, view),
            [screen.width / 2.0, screen.height - 30.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * s,
            screen.height - 54.0 * s,
            screen.width - 40.0 * s,
            3.0 * s,
        );

        let rows = self.stats_rows(sector, view, saves, icons);
        let width = (420.0 * s).min(screen.width - 24.0 * s);
        let pane = Bounds::new(
            (screen.width - width) / 2.0,
            80.0 * s,
            width,
            screen.height - 144.0 * s,
        );
        let heights: Vec<_> = rows
            .iter()
            .map(|row| row.height(metrics, width, s))
            .collect();
        let height = heights.iter().sum::<f32>();
        let style = styles.get("defaultPane");
        self.stats_scroll.set_style(style, atlas, s);
        self.stats_scroll.set_scrolling_disabled(true, false);
        let pane = if height > pane.height {
            let bar = atlas.region("scroll-knob-vertical-black").width * s;
            Bounds {
                x: pane.x - bar / 2.0,
                width: pane.width + bar,
                ..pane
            }
        } else {
            pane
        };
        let pane = self.stats_scroll.layout(pane, [width, height]);
        let mut y = pane.y + (pane.height + height) / 2.0;
        list.push_clip(self.stats_scroll.area.rect());
        for (row, height) in rows.into_iter().zip(heights) {
            list.color = WHITE;
            match row {
                StatsRow::Label { text, inset } => {
                    let pad = if inset { 10.0 * s } else { 0.0 };
                    list.text_wrapped(
                        text,
                        [pane.x + pad, y],
                        width - pad,
                        s,
                        align::TOP | align::LEFT,
                        FontKind::Default,
                    );
                }
                StatsRow::Resources => {
                    self.draw_resources(list, sector, view, pane.x + 10.0 * s, y - 12.0 * s);
                }
                StatsRow::Items { columns, values } => {
                    let cell_width = (width - 10.0 * s) / columns as f32;
                    for (index, (item, text)) in values.into_iter().enumerate() {
                        let x = pane.x + 10.0 * s + (index % columns) as f32 * cell_width;
                        let cy = y - (index / columns) as f32 * 32.0 * s - 16.0 * s;
                        let icon = view.logic.world.items[item as usize]
                            .ui_icon
                            .as_ref()
                            .unwrap();
                        self.draw_fitted_icon(list, icon, [x + 16.0 * s, cy], 32.0);
                        list.color = crate::arc::graphics::Color::LIGHT_GRAY;
                        list.text(
                            text,
                            [x + 35.0 * s, cy],
                            s,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                    }
                }
            }
            y -= height;
        }
        list.pop_clip();
        self.stats_scroll.draw_bars(list, style, s, WHITE);

        let has_base = sector.has_base(&view.logic.state);
        self.action_button(
            list,
            styles,
            metrics,
            Hit::Back,
            self.stats_back(has_base),
            view.bundle.resolve("@back"),
            "left",
            "defaultt",
            true,
        );
        if has_base {
            self.action_button(
                list,
                styles,
                metrics,
                Hit::Abandon,
                self.popup_button(true),
                view.bundle.resolve("@sector.abandon"),
                "cancel",
                "defaultt",
                true,
            );
        }
    }
}
