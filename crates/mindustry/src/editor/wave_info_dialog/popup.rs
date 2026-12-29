// Source: core/src/mindustry/editor/WaveInfoDialog.java (edit, sort, showUnits, showEffects, spawn)
// Source: core/src/mindustry/editor/MapObjectivesDialog.java (showTeamSelect)
use super::{
    draw::{draw_glyph, draw_region},
    *,
};

impl WaveInfoDialog {
    fn popup_bounds(&self) -> Bounds {
        match self.popup.as_ref().unwrap() {
            Popup::Edit => self.frame.center(312.0, 422.0),
            Popup::Confirm(_) => self.frame.center(448.0, 210.0),
            Popup::Sort => self.frame.center(486.0, 260.0),
            Popup::Spawn(_, values, total) => {
                let rows = (values.len() + 1).div_ceil(4);
                let note = if *total >= 20 { 30.0 } else { 0.0 };
                self.frame.center(488.0, 166.0 + rows as f32 * 45.0 + note)
            }
            Popup::Units(_) | Popup::Effects(_) | Popup::Team(_) => {
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height)
            }
        }
    }

    fn popup_close(&self) -> Option<Bounds> {
        if matches!(self.popup, Some(Popup::Team(_) | Popup::Confirm(_))) {
            return None;
        }
        let b = self.popup_bounds();
        let s = self.frame.scale;
        Some(Bounds::new(
            b.x + (b.width - 210.0 * s) / 2.0,
            b.y + 8.0 * s,
            210.0 * s,
            64.0 * s,
        ))
    }

    fn layout_choices(
        &mut self,
        count: usize,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        delta: f32,
    ) {
        let b = self.popup_bounds();
        let s = self.frame.scale;
        let (width, height, disable_x) = match self.popup.as_ref().unwrap() {
            Popup::Units(_) | Popup::Effects(_) => (
                b.width - 28.0 * s,
                count.div_ceil(3) as f32 * 60.0 * s,
                true,
            ),
            Popup::Spawn(_, _, total) => {
                let note = if *total >= 20 { 30.0 } else { 0.0 };
                (
                    460.0 * s,
                    (count.div_ceil(4).max(1) as f32 * 45.0 + note + 20.0) * s,
                    false,
                )
            }
            _ => return,
        };
        self.popup_scroll.set_scrolling_disabled(disable_x, false);
        self.popup_scroll
            .set_style(styles.get("defaultPane"), assets, s);
        self.popup_scroll.act(delta);
        let area = b.height - 146.0 * s;
        let visible = height.min(area);
        let pane = Bounds::new(
            b.x + 14.0 * s,
            b.y + 82.0 * s + (area - visible) / 2.0,
            b.width - 28.0 * s,
            visible,
        );
        self.popup_table = self.popup_scroll.layout(pane, [width, height]);
    }

    fn choice_bounds(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let p = self.popup_bounds();
        let cx = p.x + p.width / 2.0;
        let top = p.y + p.height;
        match self.popup.as_ref().unwrap() {
            Popup::Edit => Bounds::new(
                cx - 140.0 * s,
                top - (128.0 + index as f32 * 68.0) * s,
                280.0 * s,
                64.0 * s,
            ),
            Popup::Confirm(_) => Bounds::new(
                cx + if index == 0 { 2.0 * s } else { -202.0 * s },
                p.y + 10.0 * s,
                200.0 * s,
                54.0 * s,
            ),
            Popup::Sort if index == 3 => {
                Bounds::new(cx - 112.0 * s, top - 166.0 * s, 224.0 * s, 36.0 * s)
            }
            Popup::Sort => Bounds::new(
                cx + (index as f32 - 1.5) * 150.0 * s,
                top - 122.0 * s,
                150.0 * s,
                60.0 * s,
            ),
            Popup::Units(_) | Popup::Effects(_) => {
                let pane = self.popup_table;
                let width = pane.width / 3.0;
                Bounds::new(
                    pane.x + (index % 3) as f32 * width + 2.0 * s,
                    pane.y + pane.height - ((index / 3) as f32 * 60.0 + 58.0) * s,
                    width - 4.0 * s,
                    56.0 * s,
                )
            }
            Popup::Team(_) => Bounds::new(
                cx + (index as f32 * 48.0 - 164.0) * s,
                self.frame.height / 2.0 - 20.0 * s,
                40.0 * s,
                40.0 * s,
            ),
            Popup::Spawn(_, _, total) => {
                let pane = self.popup_table;
                let note = if *total >= 20 { 30.0 } else { 0.0 };
                Bounds::new(
                    pane.x + (10.0 + (index % 4) as f32 * 110.0) * s,
                    pane.y + pane.height - (10.0 + note + (index / 4 + 1) as f32 * 45.0) * s,
                    110.0 * s,
                    45.0 * s,
                )
            }
        }
    }

    pub(super) fn popup_hit(&self, units: &UnitWorld, world: &World) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        if self.popup_close().is_some_and(|b| b.contains(x, y)) {
            return Some(Hit::PopupClose);
        }
        if matches!(
            self.popup,
            Some(Popup::Units(_) | Popup::Effects(_) | Popup::Spawn(..))
        ) && !self.popup_scroll.area.contains(x, y)
        {
            return None;
        }
        self.popup_choices(units, world)
            .iter()
            .enumerate()
            .find(|(index, (_, enabled))| *enabled && self.choice_bounds(*index).contains(x, y))
            .map(|(index, _)| Hit::Choice(index))
    }

    fn draw_choice_icon(
        &self,
        list: &mut DrawList,
        units: &UnitWorld,
        index: usize,
        center: [f32; 2],
    ) {
        let texture = match self.popup.as_ref().unwrap() {
            Popup::Units(choice) => index
                .checked_sub(usize::from(matches!(choice, UnitChoice::Filter)))
                .map(|i| {
                    units
                        .unit_types
                        .values()
                        .filter(|u| !u.is_hidden())
                        .nth(i)
                        .unwrap()
                        .ui_icon
                        .as_ref()
                        .unwrap()
                }),
            Popup::Effects(_) => index.checked_sub(1).map(|i| {
                units
                    .status_effects
                    .iter()
                    .filter(|e| !e.is_hidden() && !e.reactive)
                    .nth(i)
                    .unwrap()
                    .ui_icon
                    .as_ref()
                    .unwrap()
            }),
            _ => unreachable!(),
        };
        if let Some(region) = texture {
            draw_region(list, region, center, 32.0 * self.frame.scale);
        } else {
            draw_glyph(list, "none", center);
        }
    }

    pub(super) fn draw_popup(
        &mut self,
        list: &mut DrawList,
        units: &UnitWorld,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        delta: f32,
    ) {
        let panel = self.popup_bounds();
        let s = self.frame.scale;
        let choices = self.popup_choices(units, world);
        self.layout_choices(choices.len(), styles, assets, delta);
        let cx = panel.x + panel.width / 2.0;
        let top = panel.y + panel.height;
        let popup = self.popup.as_ref().unwrap();
        let scroll = matches!(
            popup,
            Popup::Units(_) | Popup::Effects(_) | Popup::Spawn(..)
        );
        let title = match popup {
            Popup::Edit => "@edit.menu",
            Popup::Confirm(_) => "@confirm",
            Popup::Sort => "@waves.sort",
            Popup::Spawn(..) => "@waves.spawn.select",
            Popup::Units(UnitChoice::Filter) => "@waves.filter",
            _ => "",
        };
        let style = styles.get("defaultDialog");
        style.drawable("stageBackground").unwrap().draw(
            list,
            Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
            s,
            1.0,
        );
        style
            .drawable("background")
            .unwrap()
            .draw(list, panel, s, 1.0);
        if !title.is_empty() {
            list.color = Pal::ACCENT;
            list.text(
                bundle.resolve(title),
                [cx, top - 27.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(
                panel.x + 8.0 * s,
                top - 50.0 * s,
                panel.width - 16.0 * s,
                3.0 * s,
            );
        }
        list.color = WHITE;
        if scroll {
            list.push_clip(self.popup_scroll.area.rect());
        }
        match popup {
            Popup::Edit => list.nine_patch(
                "button",
                [cx - 148.0 * s, top - 338.0 * s, 296.0 * s, 282.0 * s],
                s,
            ),
            Popup::Sort => list.nine_patch(
                "button",
                [cx - 232.0 * s, top - 128.0 * s, 464.0 * s, 72.0 * s],
                s,
            ),
            Popup::Confirm(_) => list.text_wrapped(
                bundle.resolve("@settings.clear.confirm"),
                [cx, panel.y + panel.height / 2.0],
                panel.width - 24.0 * s,
                s,
                align::CENTER,
                FontKind::Default,
            ),
            Popup::Spawn(_, entries, total) => {
                let table = self.popup_table;
                list.nine_patch("button", table.rect(), s);
                if entries.is_empty() {
                    list.text(
                        bundle.resolve("@waves.spawn.none"),
                        [cx, table.y + table.height / 2.0],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                } else if *total >= 20 {
                    list.text(
                        bundle.format("waves.spawn.first", &["20"]),
                        [cx, table.y + table.height - 22.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
            _ => {}
        }
        for (index, (label, enabled)) in choices.into_iter().enumerate() {
            let b = self.choice_bounds(index);
            let y = b.y + b.height / 2.0;
            let center = [b.x + b.width / 2.0, y];
            let hit = Hit::Choice(index);
            let caption = bundle.resolve(&label);
            self.frame.pressed = (self.pressed == Some(hit)).then_some(index);
            list.color = WHITE;
            match popup {
                Popup::Edit => {
                    if enabled {
                        self.draw_button(list, styles, hit, b, "cleart", false);
                    }
                    list.color = if enabled {
                        WHITE
                    } else {
                        crate::arc::graphics::Color::GRAY
                    };
                    draw_glyph(
                        list,
                        ["copy", "download", "none", "refresh"][index],
                        [b.x + 28.0 * s, y],
                    );
                    list.text(
                        caption,
                        [b.x + 52.0 * s, y],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                Popup::Confirm(_) => self
                    .frame
                    .button(list, bundle, styles, index, b, &label, true),
                Popup::Sort if index == 3 => {
                    list.cursor_hit(b.rect(), Cursor::Hand);
                    self.frame
                        .checkbox(list, bundle, styles, b, &label, self.reverse, true);
                }
                Popup::Sort | Popup::Spawn(..) => {
                    self.draw_button(
                        list,
                        styles,
                        hit,
                        b,
                        "flatTogglet",
                        self.popup_checked(index, units),
                    );
                    list.color = WHITE;
                    list.text(caption, center, s, 0.0, align::CENTER, FontKind::Default);
                }
                Popup::Team(_) => {
                    let text = if index == 0 {
                        self.frame
                            .icon_button(list, styles, index, b, "cancel", "emptyi", true, false);
                        bundle.resolve("@none")
                    } else {
                        let team = &Team::base_teams()[index - 1];
                        list.cursor_hit(b.rect(), Cursor::Hand);
                        list.color = team.color;
                        list.rect(b.x, b.y, b.width, b.height);
                        team.localized(bundle)
                    };
                    self.tooltips.add(b, index, b, text, false);
                }
                Popup::Units(_) | Popup::Effects(_) => {
                    self.draw_button(list, styles, hit, b, "defaultt", false);
                    list.color = WHITE;
                    self.draw_choice_icon(list, units, index, [b.x + 28.0 * s, y]);
                    list.text(
                        ellipsis(caption, b.width - 58.0 * s, FontKind::Default, metrics, s),
                        [b.x + 46.0 * s, y],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
            }
        }
        if scroll {
            list.pop_clip();
            self.popup_scroll
                .draw_bars(list, styles.get("defaultPane"), s, WHITE);
        }
        if let Some(b) = self.popup_close() {
            self.frame.pressed = (self.pressed == Some(Hit::PopupClose)).then_some(0);
            self.frame
                .text_button(list, bundle, styles, 0, b, "@back", Some("left"), true);
        }
        self.frame.pressed = None;
    }
}
