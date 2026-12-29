// Source: core/src/mindustry/editor/WaveInfoDialog.java (setup/buildGroups)
use super::*;
use crate::arc::graphics::Color;

pub(super) fn draw_region(list: &mut DrawList, icon: &TextureRegion, center: [f32; 2], size: f32) {
    let scale = (size / icon.width).min(size / icon.height);
    list.sprite(
        &icon.name,
        center[0],
        center[1],
        icon.width * scale,
        icon.height * scale,
        0.0,
    );
}

pub(super) fn draw_glyph(list: &mut DrawList, name: &str, center: [f32; 2]) {
    crate::ui::icon_draw::centered_font(list, icon_code(name).unwrap(), icon_font(name), center);
}

impl WaveInfoDialog {
    pub(super) fn draw_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        hit: Hit,
        bounds: Bounds,
        style: &str,
        checked: bool,
    ) {
        let active = self.popup.is_none() || matches!(hit, Hit::Choice(_) | Hit::PopupClose);
        let over = active && bounds.contains(self.frame.pointer[0], self.frame.pointer[1]);
        if active {
            list.cursor_hit(bounds.rect(), Cursor::Hand);
        }
        let state = if over && self.pressed == Some(hit) {
            "down"
        } else if checked {
            "checked"
        } else if over {
            "over"
        } else {
            "up"
        };
        styles
            .get(style)
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.frame.scale, 1.0);
    }

    fn draw_empty_icon(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        hit: Hit,
        bounds: Bounds,
        glyph: &str,
        texture: Option<&TextureRegion>,
    ) {
        let over =
            self.popup.is_none() && bounds.contains(self.frame.pointer[0], self.frame.pointer[1]);
        let state = if self.pressed == Some(hit) && over {
            "imageDownColor"
        } else if over {
            "imageOverColor"
        } else {
            "imageUpColor"
        };
        list.color = styles.get("emptyi").color(state).unwrap();
        let center = [
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ];
        if self.popup.is_none() {
            list.cursor_hit(bounds.rect(), Cursor::Hand);
        }
        if let Some(icon) = texture {
            draw_region(list, icon, center, 32.0 * self.frame.scale);
        } else {
            draw_glyph(list, glyph, center);
        }
    }

    fn draw_group(
        &self,
        list: &mut DrawList,
        units: &UnitWorld,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        key: u64,
    ) {
        let b = self.row_bounds(key);
        let s = self.frame.scale;
        let top = b.y + b.height;
        let group = &self.graph.groups[self.index(key)];
        let unit = units.unit_type(group.unit_type);
        list.color = WHITE;
        list.nine_patch("button", b.rect(), s);
        self.draw_button(
            list,
            styles,
            Hit::Expand(key),
            Bounds::new(b.x, top - 46.0 * s, b.width, 46.0 * s),
            "defaultt",
            false,
        );
        let center_y = top - 23.0 * s;
        list.color = WHITE;
        draw_region(
            list,
            unit.ui_icon.as_ref().unwrap(),
            [b.x + 21.0 * s, center_y],
            32.0 * s,
        );
        list.color = Pal::ACCENT;
        list.text(
            ellipsis(
                &unit.localized_name,
                110.0 * s,
                FontKind::Default,
                metrics,
                s,
            ),
            [b.x + 40.0 * s, center_y],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.color = Color::LIGHT_GRAY;
        list.text(
            group.begin.wrapping_add(1).to_string(),
            [b.x + 153.0 * s, center_y],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        if self.expanded != Some(key) {
            return;
        }

        let [_, every, plus] = self.text_gaps;
        let amount_right = 172.0 * s + plus;
        list.color = WHITE;
        for (text, x, y) in [
            ("@waves.to", 112.0 * s, 73.0),
            ("@waves.every", 8.0 * s, 117.0),
            ("@waves.waves", 116.0 * s + every, 117.0),
            (" + ", 88.0 * s, 161.0),
            ("@waves.perspawn", amount_right, 161.0),
            ("@waves.max", 92.0 * s, 205.0),
            (" + ", 88.0 * s, 249.0),
            ("@waves.shields", amount_right, 249.0),
            ("@waves.team", 8.0 * s, 338.0),
            ("@waves.spawn", 8.0 * s, 384.0),
        ] {
            list.text(
                bundle.resolve(text),
                [b.x + x, top - y * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
    }

    fn draw_group_control(
        &mut self,
        list: &mut DrawList,
        units: &UnitWorld,
        bundle: &Bundle,
        styles: &Styles,
        hit: Hit,
        b: Bounds,
        label: &str,
    ) {
        let s = self.frame.scale;
        match hit {
            Hit::Copy(key) | Hit::Effect(key) | Hit::Unit(key) | Hit::Remove(key) => {
                let group = &self.graph.groups[self.index(key)];
                let effect = group.effect.map(|id| &units.status_effects[id as usize]);
                let (glyph, slot, texture, text) = match hit {
                    Hit::Copy(_) => ("copySmall", 0, None, bundle.resolve(label)),
                    Hit::Effect(_) => (
                        "logicSmall",
                        1,
                        effect.and_then(|e| e.ui_icon.as_ref()),
                        effect.map_or(bundle.resolve("@none"), |e| e.localized_name.as_str()),
                    ),
                    Hit::Unit(_) => ("unitsSmall", 2, None, bundle.resolve(label)),
                    Hit::Remove(_) => ("cancel", 3, None, bundle.resolve(label)),
                    _ => unreachable!(),
                };
                self.draw_empty_icon(list, styles, hit, b, glyph, texture);
                self.tooltips
                    .add(self.scroll.area, key as usize * 4 + slot, b, text, false);
            }
            Hit::Guardian(key) => {
                list.cursor_hit(b.rect(), Cursor::Hand);
                self.frame.checkbox(
                    list,
                    bundle,
                    styles,
                    b,
                    label,
                    self.graph.groups[self.index(key)].effect == Some(StatusEffects::BOSS),
                    true,
                );
            }
            Hit::Team(key) => {
                self.draw_button(list, styles, hit, b, "squarei", false);
                if let Some(team) = self.graph.groups[self.index(key)].team {
                    list.color = Team::get(team as i32).color;
                    list.rect(b.x + 7.0 * s, b.y + 7.0 * s, 24.0 * s, 24.0 * s);
                }
            }
            Hit::Spawn(_) => {
                self.draw_button(list, styles, hit, b, "defaultt", false);
                list.color = WHITE;
                list.text(
                    bundle.resolve(label),
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            _ => {}
        }
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        units: &UnitWorld,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
        assets: &impl MenuAssetSource,
        delta: f32,
        mobile: bool,
    ) {
        if !self.shown {
            return;
        }
        let s = self.frame.scale;
        self.text_gaps = ["@waves.to", "@waves.every", " + "]
            .map(|key| metrics.width(bundle.resolve(key), FontKind::Default, s));
        self.scroll.set_style(styles.get("defaultPane"), assets, s);
        self.scroll.act(delta);
        self.layout();
        self.tooltips.targets.clear();
        self.frame.background(list, bundle, styles, "@waves.title");
        let controls = self.controls();
        let pane = self.scroll.area;
        for (hit, bounds, label) in &controls {
            let b = *bounds;
            self.frame.pressed = (self.pressed == Some(*hit)).then_some(0);
            match hit {
                Hit::Filter => {
                    let texture = self
                        .filter_type
                        .map(|unit| units.unit_type(unit).ui_icon.as_ref().unwrap());
                    self.draw_empty_icon(list, styles, *hit, b, "filter", texture);
                    self.tooltips.add(b, 0, b, bundle.resolve(label), false);
                }
                Hit::Sort => self
                    .frame
                    .icon_button(list, styles, 0, b, "filter", "defaulti", true, false),
                Hit::Add => self.frame.button(list, bundle, styles, 0, b, label, true),
                Hit::Close | Hit::Edit | Hit::Random => {
                    let icon = match hit {
                        Hit::Close => "left",
                        Hit::Edit => "edit",
                        _ => "refresh",
                    };
                    self.frame
                        .text_button(list, bundle, styles, 0, b, label, Some(icon), true);
                }
                _ => {}
            }
        }
        self.frame.pressed = None;
        list.push_clip(pane.rect());
        for &key in &self.visible {
            self.draw_group(list, units, bundle, styles, metrics, key);
        }
        for (hit, bounds, label) in controls {
            self.draw_group_control(list, units, bundle, styles, hit, bounds, &label);
        }
        for f in &mut self.fields {
            f.field.mobile = mobile;
            f.field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            f.field.set_bounds(f.bounds, metrics);
            if f.kind != FieldKind::Search {
                f.field.draw(list, metrics, 1.0);
            }
        }
        if self.visible.is_empty() && !self.graph.groups.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@none.found"),
                [pane.x + pane.width / 2.0, pane.y + pane.height - 24.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.scroll
            .draw_bars(list, styles.get("defaultPane"), s, WHITE);
        let search = &mut self.fields[0];
        list.color = WHITE;
        draw_glyph(
            list,
            "zoom",
            [
                search.bounds.x - 24.0 * s,
                search.bounds.y + search.bounds.height / 2.0,
            ],
        );
        search.field.message_text = Some(bundle.resolve("@waves.search").to_owned());
        search.field.draw(list, metrics, 1.0);
        if self.graph.groups.is_empty() {
            let panel = self.panel();
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve("@waves.none"),
                [panel.x + panel.width / 2.0, panel.y + panel.height / 2.0],
                panel.width,
                s,
                align::CENTER,
                FontKind::Default,
            );
        }
        self.graph
            .draw(list, units, icons, bundle, styles, metrics, 1.0);
        if self.popup.is_some() {
            self.tooltips.targets.clear();
            self.draw_popup(list, units, world, bundle, styles, metrics, assets, delta);
        }
        list.reset();
    }
}
