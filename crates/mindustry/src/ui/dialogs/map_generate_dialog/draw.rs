// Source: core/src/mindustry/editor/MapGenerateDialog.java
// Source: core/src/mindustry/maps/filters/FilterOption.java
// Source: core/src/mindustry/maps/filters/MirrorFilter.java
// Source: core/src/mindustry/ui/BorderImage.java
use super::*;
use crate::{
    arc::util::strings::auto_fixed,
    graphics::{
        Drawf, Pal,
        draw::{FontKind, Primitive, align},
    },
    maps::filters::MirrorFilter,
    ui::{
        element::{TextMetrics, WHITE, rgba},
        fonts::{icon_code, icon_font},
        icon_draw,
    },
};

// Iconc block glyphs generated from core/assets/icons/icons.properties.
fn type_icon(class: &str) -> char {
    match class {
        "noise" => '\u{f8c6}',
        "scatter" => '\u{f7cb}',
        "terrain" => '\u{f7d7}',
        "distort" => '\u{f8c5}',
        "riverNoise" => '\u{f8fd}',
        "ore" => '\u{f8c4}',
        "oreMedian" => '\u{f8c3}',
        "median" => '\u{f8df}',
        "blend" => '\u{f67e}',
        "mirror" => '\u{f8ce}',
        "clear" => '\u{f8ec}',
        "coreSpawn" => '\u{f869}',
        "enemySpawn" => '\u{f8ff}',
        "spawnPath" => '\u{f6b7}',
        "logic" => '\u{f7e4}',
        _ => unreachable!(),
    }
}

fn center(bounds: Bounds) -> [f32; 2] {
    [
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    ]
}

fn draw_block(list: &mut DrawList, world: &World, value: &ContentRef, bounds: Bounds) {
    let block = world.resolve_block(value);
    list.color = WHITE;
    if block.is_air() {
        list.glyph_region_fit(icon_code("none").unwrap(), FontKind::Icon, bounds.rect());
    } else {
        let icon = block.ui_icon.as_ref().unwrap();
        let fit = (bounds.width / icon.width).min(bounds.height / icon.height);
        let [x, y] = center(bounds);
        list.sprite(&icon.name, x, y, icon.width * fit, icon.height * fit, 0.0);
    }
}

impl MapGenerateDialog {
    fn background(&self, list: &mut DrawList, bounds: Bounds, styles: &Styles, title: &str) {
        let s = self.scale;
        let dialog = styles.get("defaultDialog");
        dialog.drawable("stageBackground").unwrap().draw(
            list,
            Bounds::new(0.0, 0.0, self.width, self.height),
            s,
            1.0,
        );
        dialog
            .drawable("background")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        list.color = Pal::ACCENT;
        list.text(
            title,
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height - 30.0 * s,
            ],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            bounds.x + 20.0 * s,
            bounds.y + bounds.height - 54.0 * s,
            bounds.width - 40.0 * s,
            3.0 * s,
        );
    }

    fn draw_preview(&self, list: &mut DrawList, styles: &Styles) {
        let s = self.scale;
        let bounds = self.preview_bounds();
        let [x, y] = center(bounds);
        if self.preview.uploaded {
            list.color = WHITE;
            list.sprite(
                self.preview_region(),
                x,
                y,
                bounds.width,
                bounds.height,
                0.0,
            );
        }
        list.color = Pal::GRAY;
        list.push(Primitive::Polyline {
            points: vec![
                [bounds.x, bounds.y],
                [bounds.x + bounds.width, bounds.y],
                [bounds.x + bounds.width, bounds.y + bounds.height],
                [bounds.x, bounds.y + bounds.height],
            ],
            stroke: 4.0 * s,
            closed: true,
        });
        for filter in &self.filters {
            let FilterKind::Mirror(mirror) = &filter.kind else {
                continue;
            };
            let px = bounds.x + mirror.axis_x.clamp(0.0, 1.0) * bounds.width;
            let py = bounds.y + mirror.axis_y.clamp(0.0, 1.0) * bounds.height;
            let clip = |direction: &mut Vec2| {
                MirrorFilter::clip_half_line(
                    direction,
                    bounds.x - px,
                    bounds.y - py,
                    bounds.x + bounds.width - px,
                    bounds.y + bounds.height - py,
                );
            };
            let mut forward = Vec2::ZERO;
            forward.trns(mirror.angle as f32 - 90.0, 99_999.0);
            clip(&mut forward);
            let mut backward = Vec2::new(-forward.x, -forward.y);
            clip(&mut backward);
            for (stroke, color) in [(8.0, Pal::DARKER_GRAY), (3.0, Pal::ACCENT)] {
                list.stroke = stroke * s;
                list.color = color;
                list.line(
                    [px + forward.x, py + forward.y],
                    [px + backward.x, py + backward.y],
                );
            }
            Drawf::fill_poly(
                list,
                px,
                py,
                24,
                4.0 * s,
                0.0,
                Pal::DARKER_GRAY,
                Pal::ACCENT,
                s,
            );
        }
        if self.preview.generating() && self.dragging_mirror.is_none() {
            styles.drawables["black8"].draw(list, self.preview_area(), s, 1.0);
            list.color = WHITE;
            icon_draw::centered(list, icon_code("refresh").unwrap(), [x, y]);
        }
    }

    fn state(&self, hit: Hit, bounds: Bounds, enabled: bool) -> &'static str {
        if enabled && self.pressed == Some(hit) {
            "down"
        } else if enabled && self.over(bounds) {
            "over"
        } else {
            "up"
        }
    }

    fn draw_card(
        &self,
        list: &mut DrawList,
        card: Card,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let b = card.bounds;
        list.color = WHITE;
        list.nine_patch("pane", b.rect(), s);
        list.color = Pal::GRAY;
        list.rect(b.x, b.y + b.height - 42.0 * s, b.width, 42.0 * s);
        list.color = WHITE;
        let class = self.filters[card.index]
            .class_tag()
            .rsplit('.')
            .next()
            .unwrap();
        let key = format!(
            "@filter.{}",
            class.trim_end_matches("Filter").to_lowercase()
        );
        list.text_wrapped(
            bundle.resolve(&key),
            [b.x + 6.0 * s, b.y + b.height - 21.0 * s],
            100.0 * s,
            s,
            align::LEFT,
            FontKind::Default,
        );
        for (action, bounds) in card.actions {
            let pressed = self.pressed == Some(Hit::Card(card.index, action));
            list.color = styles
                .get("geni")
                .color(if pressed {
                    "imageDownColor"
                } else {
                    "imageUpColor"
                })
                .unwrap();
            icon_draw::centered(list, icon_code(action.labels().0).unwrap(), center(bounds));
        }
        let active = self.popup.is_none() && !self.edit_shown && self.over(self.card_pane());
        for (option, (value, bounds)) in card.options.into_iter().enumerate() {
            let hit = Hit::Option(card.index, option);
            let hover = active && self.over(bounds);
            let [x, y] = center(bounds);
            let key = format!("@filter.option.{}", value.name());
            let label = bundle.resolve(&key);
            match value {
                FilterOption::Slider {
                    value, min, max, ..
                } => {
                    let style = styles.get("defaultSlider");
                    style
                        .drawable("background")
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    let knob = if self
                        .slider
                        .is_some_and(|(i, o, _)| i == card.index && o == option)
                    {
                        "knobDown"
                    } else if hover {
                        "knobOver"
                    } else {
                        "knob"
                    };
                    let fraction = ((value - min) / (max - min)).clamp(0.0, 1.0);
                    let knob_x = bounds.x + 4.0 * s + fraction * (bounds.width - 37.0 * s);
                    style.drawable(knob).unwrap().draw(
                        list,
                        Bounds::new(
                            knob_x.round(),
                            bounds.y.round(),
                            (29.0 * s).round(),
                            bounds.height.round(),
                        ),
                        s,
                        1.0,
                    );
                    list.color = WHITE;
                    let text = auto_fixed(value, 2);
                    let width = metrics.width(&text, FontKind::Outline, s);
                    list.text_wrapped(
                        label,
                        [bounds.x + 11.0 * s, y],
                        bounds.width - 28.0 * s - width,
                        s,
                        align::LEFT,
                        FontKind::Outline,
                    );
                    list.text(
                        text,
                        [bounds.x + bounds.width - 11.0 * s, y],
                        s,
                        0.0,
                        align::RIGHT,
                        FontKind::Outline,
                    );
                }
                FilterOption::Toggle { value, .. } => {
                    let check = match (value, hover) {
                        (true, true) => "checkboxOnOver",
                        (true, false) => "checkboxOn",
                        (false, true) => "checkboxOver",
                        (false, false) => "checkboxOff",
                    };
                    styles.get("defaultCheck").drawable(check).unwrap().draw(
                        list,
                        Bounds::new(bounds.x, bounds.y, 32.0 * s, 32.0 * s),
                        s,
                        1.0,
                    );
                    list.color = WHITE;
                    list.text(
                        label,
                        [bounds.x + 38.0 * s, y],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                FilterOption::Code | FilterOption::Block { .. } => {
                    let state = self.state(hit, bounds, active);
                    styles
                        .get("defaultb")
                        .drawable(state)
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    let icon = Bounds::new(x - 12.0 * s, y - 12.0 * s, 24.0 * s, 24.0 * s);
                    list.color = WHITE;
                    if let FilterOption::Block { value, .. } = value {
                        draw_block(list, world, &value, icon);
                    } else {
                        list.glyph_region_fit(
                            icon_code("pencil").unwrap(),
                            FontKind::Icon,
                            icon.rect(),
                        );
                    }
                    list.text(
                        label,
                        [bounds.x + bounds.width + 4.0 * s, y],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
            }
        }
    }

    fn draw_scrollbar(&self, list: &mut DrawList, styles: &Styles) {
        if let Some((track, knob)) = self.scrollbar() {
            let style = styles.get("defaultPane");
            style
                .drawable("vScroll")
                .unwrap()
                .draw(list, track, self.scale, 1.0);
            style
                .drawable("vScrollKnob")
                .unwrap()
                .draw(list, knob, self.scale, 1.0);
        }
    }

    fn draw_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        metrics: &impl TextMetrics,
        hit: Hit,
        bounds: Bounds,
        label: &str,
        icon: &str,
        active: bool,
    ) {
        let s = self.scale;
        let state = self.state(hit, bounds, active);
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, s, 1.0);
        let [x, y] = center(bounds);
        let width = metrics
            .width(label, FontKind::Default, s)
            .min(bounds.width - 36.0 * s);
        list.color = WHITE;
        icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            icon_font(icon),
            [x - (width + 6.0 * s) / 2.0, y],
        );
        list.text_wrapped(
            label,
            [x + 18.0 * s, y],
            bounds.width - 36.0 * s,
            s,
            align::CENTER,
            FontKind::Default,
        );
    }

    fn draw_popup(
        &self,
        list: &mut DrawList,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let (pane, _, controls) = self.popup_layout();
        let title = match self.popup.as_ref().unwrap() {
            Popup::Add => "@add".to_owned(),
            Popup::Blocks { filter, option, .. } => {
                format!(
                    "@filter.option.{}",
                    self.filters[*filter].options()[*option].name()
                )
            }
        };
        self.background(list, self.popup_bounds(), styles, bundle.resolve(&title));
        list.push_clip(pane.rect());
        if matches!(self.popup, Some(Popup::Add)) {
            crate::ui::styles::Drawable::Atlas("button").draw(list, pane, s, 1.0);
        }
        for (hit, bounds) in controls {
            match hit {
                Hit::Block(index) => {
                    let Some(Popup::Blocks { choices, .. }) = &self.popup else {
                        unreachable!()
                    };
                    draw_block(list, world, &choices[index], bounds);
                }
                Hit::Type(_) | Hit::DefaultOres => {
                    let (icon, label) = match hit {
                        Hit::Type(class) => (
                            type_icon(class),
                            format!("@filter.{}", class.to_lowercase()),
                        ),
                        _ => (icon_code("refresh").unwrap(), "@filter.defaultores".into()),
                    };
                    let state = self.state(hit, bounds, self.over(pane));
                    styles
                        .get("flatt")
                        .drawable(state)
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    list.color = WHITE;
                    list.text(
                        format!("{icon} {}", bundle.resolve(&label)),
                        [bounds.x + 5.0 * s, bounds.y + bounds.height / 2.0],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
                _ => unreachable!(),
            }
        }
        list.pop_clip();
        self.draw_scrollbar(list, styles);
        self.draw_button(
            list,
            styles,
            metrics,
            Hit::Back,
            self.popup_back(),
            bundle.resolve("@back"),
            "left",
            true,
        );
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.background(
            list,
            Bounds::new(0.0, 0.0, self.width, self.height),
            styles,
            bundle.resolve("@editor.generate"),
        );
        self.draw_preview(list, styles);
        let pane = self.card_pane();
        list.push_clip(pane.rect());
        if self.filters.is_empty() {
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve("@filters.empty"),
                [pane.x, pane.y + pane.height - 24.0 * self.scale],
                200.0 * self.scale,
                self.scale,
                align::LEFT,
                FontKind::Default,
            );
        } else {
            for card in self.cards().0 {
                if card.bounds.y < pane.y + pane.height
                    && card.bounds.y + card.bounds.height > pane.y
                {
                    self.draw_card(list, card, world, bundle, styles, metrics);
                }
            }
        }
        list.pop_clip();
        if self.popup.is_none() {
            self.draw_scrollbar(list, styles);
        }
        for (hit, bounds, label, icon) in self.footer() {
            self.draw_button(
                list,
                styles,
                metrics,
                hit,
                bounds,
                bundle.resolve(label),
                icon,
                self.popup.is_none() && !self.edit_shown,
            );
        }
        if self.popup.is_some() {
            self.draw_popup(list, world, bundle, styles, metrics);
        } else if self.edit_shown {
            self.draw_edit(list, bundle, styles);
        }
        list.reset();
    }

    fn draw_edit(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let s = self.scale;
        let bounds = Bounds::new(0.0, 0.0, self.width, self.height);
        let dialog = styles.get("defaultDialog");
        dialog
            .drawable("stageBackground")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        dialog
            .drawable("background")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve("@editor.export"),
            [self.width / 2.0, self.height - 30.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * s,
            self.height - 54.0 * s,
            self.width - 40.0 * s,
            3.0 * s,
        );
        list.push_clip(self.edit_pane().rect());
        crate::ui::styles::Drawable::Atlas("button").draw(list, self.edit_panel(), s, 1.0);
        list.pop_clip();
        for (hit, bounds, label, icon) in self.edit_controls() {
            let back = hit == EditHit::Back;
            if !back {
                list.push_clip(self.edit_pane().rect());
            }
            let enabled = hit != EditHit::Paste || self.clipboard_available;
            let state = if enabled && self.edit_pressed == Some(hit) {
                "down"
            } else if enabled && bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get(if back { "defaultt" } else { "flatt" })
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = if enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            crate::ui::icon_draw::centered_font(
                list,
                icon_code(icon).unwrap(),
                crate::ui::fonts::icon_font(icon),
                [bounds.x + 28.0 * s, bounds.y + bounds.height / 2.0],
            );
            list.text(
                bundle.resolve(label),
                [bounds.x + 52.0 * s, bounds.y + bounds.height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            if !back {
                list.pop_clip();
            }
        }
    }
}
