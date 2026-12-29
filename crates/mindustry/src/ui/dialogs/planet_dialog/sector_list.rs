// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java (rebuildExpand, rebuildList)
use super::{CampaignView, Hit, PlanetDialog, PlanetMode};
use crate::{
    arc::scene::ui::text_field::{TextFieldCommand, TextFieldStyle},
    game::Saves,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{ContentIcons, icon_code},
        icon_draw::{centered, centered_font},
        menu_builder::MenuAssetSource,
    },
};

impl PlanetDialog {
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search.cancel_native_repeat(field_id);
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown && self.sectors_shown && !self.popup_shown() && self.search.focused())
            .then(|| self.search.instance_id())
    }

    pub(crate) fn input_search(
        &mut self,
        event: &UiInput,
        view: &CampaignView<'_>,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if self.popup_shown() || !self.sectors_shown || !self.has_sector_list(view) {
            return Ok(Vec::new());
        }
        let response = self.search.input(event, metrics);
        if response.changed {
            self.search_text = self.search.text().map_err(std::io::Error::other)?;
            self.list_scroll = 0.0;
        }
        Ok(response
            .commands
            .into_iter()
            .filter_map(|command| match command {
                TextFieldCommand::Typed(_) => None,
                TextFieldCommand::TraverseFocus { .. } => Some(UiAction::TextFieldCommand(
                    TextFieldCommand::OnscreenKeyboard(false),
                )),
                command => Some(UiAction::TextFieldCommand(command)),
            })
            .collect())
    }

    pub(super) fn has_sector_list(&self, view: &CampaignView<'_>) -> bool {
        self.mode != PlanetMode::PlanetLaunch
            && !(self.mobile && self.viewport[1] > self.viewport[0])
            && view.planets.all[self.state.planet as usize]
                .sectors
                .iter()
                .any(|sector| sector.has_base(&view.logic.state))
    }

    pub(super) fn draw_sector_list(
        &mut self,
        list: &mut DrawList,
        view: &CampaignView<'_>,
        saves: &Saves,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        icons: &ContentIcons,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let attacked = view.planets.all[self.state.planet as usize]
            .sectors
            .iter()
            .filter(|sector| sector.is_attacked(&view.logic.state, view.logic.network_client))
            .count();
        let mut title = view.bundle.resolve("@sectorlist").to_owned();
        if attacked > 0 {
            let count = format!("[red]{attacked}[]");
            title.push_str("\n[red]⚠[lightgray] ");
            title.push_str(&view.bundle.format("sectorlist.attacked", &[&count]));
        }
        let button = self.list_button();
        let state = self.button_state(Hit::Expand, button, self.sectors_shown);
        styles
            .get("squareTogglet")
            .drawable(state)
            .unwrap()
            .draw(list, button, s, 1.0);
        let arrow = if self.sectors_shown {
            "upOpen"
        } else {
            "downOpen"
        };
        let cy = button.y + button.height / 2.0;
        list.color = WHITE;
        centered(list, icon_code(arrow).unwrap(), [button.x + 23.0 * s, cy]);
        list.text(
            title,
            [button.x + 43.0 * s, cy],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        self.sector_rows.clear();
        if !self.sectors_shown {
            return;
        }

        let pane = self.list_bounds();
        styles.drawables["black8"].draw(list, pane, s, 1.0);
        let glyph = icon_code("zoom").unwrap();
        let image_size = atlas.glyph_min_size(glyph, FontKind::Icon);
        let image_left = pane.x + 8.0 * s;
        let top = pane.y + pane.height;
        let center_y = top - 25.0 * s;
        list.color = WHITE;
        centered(list, glyph, [image_left + image_size / 2.0, center_y]);
        let field_x = image_left + image_size + 4.0 * s;
        let field = Bounds::new(
            field_x,
            top - 50.0 * s,
            pane.x + pane.width - field_x,
            50.0 * s,
        );
        self.search.scale = s;
        self.search.mobile = self.mobile;
        self.search.style = TextFieldStyle::from_style(styles.get("defaultField"), atlas, s);
        self.search.set_bounds(field, metrics);
        self.search.prepare(metrics);
        self.search.draw(list, metrics, 1.0);

        let sectors = self.sectors(view, saves);
        let content = Bounds::new(pane.x, pane.y, pane.width, pane.height - 50.0 * s);
        let make_row = |sector: &&crate::type_::Sector| {
            let attacked = sector.is_attacked(&view.logic.state, view.logic.network_client);
            let preset = sector
                .preset
                .map(|id| &view.presets.all[id as usize])
                .filter(|preset| preset.require_unlock);
            let name = self.name_with_icon(sector, view, icons);
            let pad = if attacked || preset.is_some() {
                28.0 * s
            } else {
                0.0
            };
            let width = content.width - 29.0 * s - pad;
            let height = metrics
                .wrapped_height(&name, FontKind::Default, s, width)
                .max(24.0 * s);
            (attacked, preset, name, pad, width, height)
        };
        let rows: Vec<_> = sectors.iter().map(make_row).collect();
        let height = rows.iter().map(|row| row.5 + 18.0 * s).sum::<f32>();
        self.list_scroll = self.list_scroll.min((height - content.height).max(0.0));
        let mut y = top - 50.0 * s + self.list_scroll;
        list.push_clip(content.rect());
        if rows.is_empty() {
            list.text(
                view.bundle.resolve("@none.found"),
                [content.x + content.width / 2.0, y - 10.0 * s],
                s,
                0.0,
                align::CENTER | align::TOP,
                FontKind::Default,
            );
        }
        for (sector, (attacked, preset, name, pad, width, text_height)) in
            sectors.into_iter().zip(rows)
        {
            let row_height = text_height + 12.0 * s;
            let bounds = Bounds::new(
                content.x + 3.0 * s,
                y - row_height - 3.0 * s,
                content.width - 6.0 * s,
                row_height,
            );
            y -= row_height + 6.0 * s;
            self.sector_rows.push((sector.key, bounds));
            let state = self.button_state(
                Hit::Sector(sector.key),
                bounds,
                self.selected == Some(sector.key),
            );
            styles
                .get("underlineb")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            let left = bounds.x + 13.0 * s;
            let cy = bounds.y + bounds.height / 2.0;
            if attacked {
                list.color = Pal::ACCENT;
                list.color.lerp(
                    Pal::REMOVE,
                    crate::arc::math::Mathf::absin(view.logic.time.global_time, 9.0, 1.0),
                );
                centered_font(
                    list,
                    icon_code("warning").unwrap(),
                    FontKind::Default,
                    [left + 12.0 * s, cy],
                );
            } else if let Some(region) = preset.and_then(|preset| preset.ui_icon.as_ref()) {
                self.draw_fitted_icon(list, region, [left + 12.0 * s, cy], 24.0);
            }
            list.color = WHITE;
            list.text_wrapped(
                name,
                [left + pad, cy],
                width,
                s,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
    }
}
