// Source: core/src/mindustry/editor/MapLocalesDialog.java
use super::{Bounds, Field, Hit, MapLocalesDialog, Page, PropertyStatus, TextMetrics};
use crate::{
    arc::{graphics::Color, scene::ui::text_field::TextFieldStyle},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Bundle, Styles,
        element::{WHITE, rgba},
        fonts::icon_code,
        icon_draw,
        menu_builder::MenuAssetSource,
    },
};

fn status_color(status: PropertyStatus) -> Color {
    match status {
        PropertyStatus::Correct => Pal::GRAY,
        PropertyStatus::Missing => Pal::ACCENT,
        PropertyStatus::Same => Pal::TECH_BLUE,
    }
}

impl MapLocalesDialog {
    fn draw_cards(&self, list: &mut DrawList, bundle: &Bundle) {
        let s = self.frame.scale;
        let pane = self.pane();
        let view = matches!(self.page, Page::View(_));
        list.color = Pal::GRAY;
        for y in [pane.y - 3.0 * s, pane.y + pane.height] {
            list.rect(pane.x, y, pane.width, 3.0 * s);
        }
        list.push_clip(pane.rect());
        if self.cards.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@empty"),
                [pane.x + pane.width / 2.0, pane.y + pane.height / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for (card, b) in self.cards.iter().zip(self.card_bounds()) {
            let status = self.model.property_status(
                &card.key,
                self.model.locales[&card.locale]
                    .get(&card.key)
                    .map(String::as_str),
                &card.locale,
                view,
            );
            list.color = if card.duplicate {
                rgba(0xf25555ff)
            } else {
                status_color(status)
            };
            list.nine_patch("white-pane", b.rect(), s);
            if view {
                let title = &self
                    .locale_names
                    .iter()
                    .find(|(locale, _)| *locale == card.locale)
                    .unwrap()
                    .1;
                list.color = Pal::ACCENT;
                list.text(
                    title,
                    [b.x + 8.0 * s, b.y + b.height - 22.0 * s],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                list.rect(
                    b.x + 5.0 * s,
                    b.y + b.height - 43.0 * s,
                    b.width - 10.0 * s,
                    3.0 * s,
                );
            }
        }
        list.pop_clip();
    }

    fn draw_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        id: usize,
        hit: &Hit,
        b: Bounds,
        label: &str,
        enabled: bool,
    ) {
        let s = self.frame.scale;
        let down = self.frame.pressed == Some(id);
        let over = b.contains(self.frame.pointer[0], self.frame.pointer[1]);
        let cx = b.x + b.width / 2.0;
        let cy = b.y + b.height / 2.0;
        if enabled {
            list.cursor_hit(b.rect(), crate::ui::fonts::Cursor::Hand);
        }
        match hit {
            Hit::ApplyAll => {
                self.frame.checkbox(
                    list,
                    bundle,
                    styles,
                    b,
                    label,
                    self.model.apply_to_all,
                    true,
                );
                return;
            }
            Hit::Expand(_) | Hit::Collapse => {
                let style = styles.get("emptyTogglei");
                list.color = style
                    .color(if down {
                        "imageDownColor"
                    } else if label == "upOpen" {
                        "imageCheckedColor"
                    } else {
                        "imageUpColor"
                    })
                    .unwrap();
                icon_draw::centered(list, icon_code(label).unwrap(), [cx, cy]);
                return;
            }
            Hit::Filter
            | Hit::Clear
            | Hit::Remove(_)
            | Hit::More(_)
            | Hit::LocaleEdit(_)
            | Hit::DeleteLocale(_) => {
                let style = if matches!(hit, Hit::LocaleEdit(_) | Hit::DeleteLocale(_)) {
                    "flati"
                } else {
                    "emptyi"
                };
                self.frame
                    .icon_button(list, styles, id, b, label, style, true, false);
                return;
            }
            Hit::Toggle(status) => {
                list.color = status_color(*status);
                list.nine_patch("white-pane", b.rect(), s);
                list.color = WHITE;
                let icon = if self.model.shows_status(*status) {
                    "ok"
                } else {
                    "cancel"
                };
                icon_draw::centered(list, icon_code(icon).unwrap(), [b.x + 30.0 * s, cy]);
                list.color = if over { Pal::ACCENT } else { Color::LIGHT_GRAY };
                list.text_wrapped(
                    bundle.resolve(label),
                    [cx + 20.0 * s, cy],
                    b.width - 72.0 * s,
                    s,
                    align::CENTER,
                    FontKind::Outline,
                );
                return;
            }
            _ => {}
        }
        let (style, checked) = match hit {
            Hit::Locale(code) | Hit::ChooseLocale(code) => {
                ("flatTogglet", *code == self.model.selected_locale)
            }
            Hit::SearchByValue(value) => ("togglet", *value == self.model.search_by_value),
            Hit::PickIcon(_) => ("flati", false),
            Hit::Copy
            | Hit::Paste
            | Hit::Revert
            | Hit::Other
            | Hit::View
            | Hit::Icon
            | Hit::RevertProperty => ("flatt", false),
            _ => ("defaultt", false),
        };
        let state = if !enabled && style != "flatt" {
            "disabled"
        } else if down {
            "down"
        } else if checked {
            "checked"
        } else if enabled && over {
            "over"
        } else {
            "up"
        };
        styles
            .get(style)
            .drawable(state)
            .unwrap()
            .draw(list, b, s, 1.0);
        if let Hit::PickIcon(index) = hit {
            self.icons.draw(list, *index, b, s);
            return;
        }
        let icon = match hit {
            Hit::Back => Some("left"),
            Hit::Apply | Hit::Confirm => Some("ok"),
            Hit::Edit => Some("edit"),
            Hit::Add | Hit::AddLocale | Hit::Missing(..) | Hit::Other => Some("add"),
            Hit::Copy => Some("copy"),
            Hit::Paste => Some("download"),
            Hit::Revert | Hit::RevertProperty => Some("undo"),
            Hit::View => Some("zoom"),
            Hit::Icon => Some("image"),
            Hit::Cancel => Some("cancel"),
            _ => None,
        };
        let text = bundle.resolve(label);
        let margin = if style == "flatt" { 12.0 * s } else { 6.0 * s };
        let glyph = if icon.is_some() { 40.0 * s } else { 0.0 };
        let available = b.width - 2.0 * margin - glyph;
        let natural = metrics.width(text, FontKind::Default, s);
        let scale = if natural > available {
            s * available / natural
        } else {
            s
        };
        let left = if style == "flatt" {
            b.x + margin
        } else {
            cx - (glyph + natural * scale / s) / 2.0
        };
        list.color = if enabled { WHITE } else { Color::GRAY };
        if let Some(icon) = icon {
            icon_draw::centered(list, icon_code(icon).unwrap(), [left + 16.0 * s, cy]);
        }
        list.text(
            text,
            [left + glyph, cy],
            scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if self.init_fields {
            self.new_name
                .set_text(bundle.resolve("@locales.property.name"), metrics);
            self.new_value
                .set_text(bundle.resolve("@locales.property.text"), metrics);
            self.new_name.max_length = 64;
            self.new_value.max_length = 1000;
            self.search.max_length = 64;
            self.icon_search.max_length = 64;
            self.search.set_text(&self.model.search, metrics);
            self.init_fields = false;
        }
        if self.rebuild {
            self.rebuild_cards(metrics);
        }
        let s = self.frame.scale;
        let title;
        let header = match &self.page {
            Page::Main | Page::ConfirmClose => "@editor.locales",
            Page::Filter => "@locales.filter",
            Page::View(key) => {
                title = bundle.format("locales.viewing", &[key]);
                &title
            }
            Page::Icons(..) => "@locales.addicon",
            Page::AddLocale => "@add",
            Page::ConfirmDelete(_) => "@confirm",
            Page::Edit | Page::Locale(_) | Page::Property(..) => "@edit",
        };
        self.frame.background(list, bundle, styles, header);
        self.search.message_text = Some(
            bundle
                .resolve(if self.model.search_by_value {
                    "@locales.searchvalue"
                } else if matches!(self.page, Page::View(_)) {
                    "@locales.searchlocale"
                } else {
                    "@locales.searchname"
                })
                .into(),
        );
        self.icon_search.message_text = Some(bundle.resolve("@search").into());
        let pane = self.pane();
        match self.page {
            Page::Main => {
                let lang = self.lang_pane();
                list.color = WHITE;
                list.nine_patch(
                    "button",
                    [
                        0.0,
                        lang.y - 66.0 * s,
                        lang.width + 12.0 * s,
                        lang.height + 72.0 * s,
                    ],
                    s,
                );
                list.nine_patch("button", self.addition().rect(), s);
                self.draw_cards(list, bundle);
            }
            Page::View(_) => self.draw_cards(list, bundle),
            Page::Icons(..) => {
                list.push_clip(pane.rect());
                self.icons.draw_separators(list, pane, &self.scroll, s);
                list.pop_clip();
            }
            Page::Filter => {
                list.color = WHITE;
                list.text(
                    bundle.resolve("@search"),
                    [self.frame.width / 2.0, self.filter_top() - 14.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            Page::ConfirmClose | Page::ConfirmDelete(_) => {
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve(if self.page == Page::ConfirmClose {
                        "@editor.savechanges"
                    } else {
                        "@locales.deletelocale"
                    }),
                    [self.frame.width / 2.0, self.frame.height / 2.0 + 145.0 * s],
                    640.0 * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            _ => {}
        }
        let style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        let mobile = self.mobile;
        for (id, b) in self.fields() {
            let clipped = matches!(id, Field::Name(_) | Field::Value(_));
            if clipped {
                list.push_clip(pane.rect());
            }
            let field = self.field_mut(&id);
            field.mobile = mobile;
            field.scale = s;
            field.style = style.clone();
            field.set_bounds(b, metrics);
            field.prepare(metrics);
            field.draw(list, metrics, 1.0);
            if clipped {
                list.pop_clip();
            }
        }
        let buttons = self.buttons();
        self.frame.pressed = self
            .pressed
            .as_ref()
            .and_then(|hit| buttons.iter().position(|(button, ..)| button == hit));
        for (i, (hit, r, label, enabled)) in buttons.into_iter().enumerate() {
            let clip = self.clip_for_hit(&hit);
            if let Some(clip) = clip {
                list.push_clip(clip.rect());
            }
            self.draw_button(list, bundle, styles, metrics, i, &hit, r, &label, enabled);
            if clip.is_some() {
                list.pop_clip();
            }
        }
        if self.page == Page::Main {
            self.lang_scroll
                .draw(list, styles, self.lang_pane(), self.lang_height(), s);
        }
        self.scroll
            .draw(list, styles, pane, self.content_height(), s);
    }
}
