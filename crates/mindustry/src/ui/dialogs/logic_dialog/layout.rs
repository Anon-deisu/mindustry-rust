// Source: core/src/mindustry/logic/LogicDialog.java (setup, showAddDialog)
// Source: core/src/mindustry/core/UI.java (showConfirm, showTextInput)
// Source: core/src/mindustry/ui/dialogs/BaseDialog.java
use super::*;

impl LogicDialog {
    fn inner(&self, window: Bounds) -> Bounds {
        let [left, right, top, bottom] = self.window_padding;
        Bounds::new(
            window.x + left,
            window.y + bottom,
            window.width - left - right,
            window.height - top - bottom,
        )
    }

    pub(super) fn screen(&self) -> Bounds {
        Bounds::new(0.0, 0.0, self.width, self.height)
    }

    pub(super) fn canvas_bounds(&self) -> Bounds {
        let content = self.inner(self.screen());
        let pad = 3.0 * self.scale;
        let bar = (if self.portrait() { 140.0 } else { 70.0 }) * self.scale + pad * 2.0;
        Bounds::new(
            content.x + pad,
            content.y + bar + pad,
            content.width - pad * 2.0,
            content.height - bar - pad * 2.0,
        )
    }

    // Dialog.buttons pads every cell by 3 on all four sides.
    fn footer(&self, index: usize, columns: usize, width: f32, row: usize) -> Bounds {
        let s = self.scale;
        let content = self.inner(self.screen());
        let stride = (width + 6.0) * s;
        Bounds::new(
            content.x
                + (content.width - columns as f32 * stride) * 0.5
                + index as f32 * stride
                + 3.0 * s,
            content.y + (6.0 + row as f32 * 70.0) * s,
            width * s,
            64.0 * s,
        )
    }

    pub(super) fn toolbar(&self, index: usize) -> Bounds {
        if self.portrait() {
            self.footer(index % 2, 2, 160.0, 1 - index / 2)
        } else {
            self.footer(index, 4, 160.0, 0)
        }
    }

    pub(super) fn back(&self) -> Bounds {
        match self.page {
            Page::Clear | Page::Rename => self.prompt_button(false),
            Page::Variables { globals: false, .. } => self.footer(0, 2, 210.0, 0),
            _ => self.footer(0, 1, 210.0, 0),
        }
    }

    pub(super) fn globals_button(&self) -> Bounds {
        self.footer(1, 2, 210.0, 0)
    }

    pub(super) fn variable_buttons(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        bundle: &Bundle,
        assets: &impl MenuAssetSource,
        active: bool,
    ) {
        self.button(
            list,
            styles,
            assets,
            Hit::Back,
            bundle.resolve("@back"),
            Some("left"),
            self.footer(0, 2, 210.0, 0),
            active,
            false,
        );
        self.button(
            list,
            styles,
            assets,
            Hit::Globals,
            bundle.resolve("@logic.globals"),
            Some("list"),
            self.globals_button(),
            active,
            false,
        );
    }

    pub(super) fn pane(&self) -> Bounds {
        let content = self.inner(self.screen());
        let s = self.scale;
        // 76 for buttons, 11 for BaseDialog.titleImage, 6 on each side of cont.
        Bounds::new(
            content.x + 6.0 * s,
            content.y + 82.0 * s,
            content.width - 12.0 * s,
            content.height - self.line_height - 99.0 * s,
        )
    }

    pub(super) fn menu_height(&self, count: usize) -> f32 {
        (count as f32 * 60.0 + 20.0) * self.scale + self.button_padding[2] + self.button_padding[3]
    }

    pub(super) fn menu_panel(&self, count: usize) -> Bounds {
        let pane = self.pane();
        let [left, right, _, _] = self.button_padding;
        let width = 280.0 * self.scale + left + right;
        let margin = 10.0 * self.scale;
        let content = self.menu_height(count);
        let y = pane.y + pane.height + self.edit_scroll.min((content - pane.height).max(0.0))
            - (pane.height - content).max(0.0) * 0.5;
        Bounds::new(
            pane.x + (pane.width - width) * 0.5,
            y - content + margin,
            width,
            content - 2.0 * margin,
        )
    }

    pub(super) fn menu_button(&self, index: usize, count: usize) -> Bounds {
        let panel = self.menu_panel(count);
        let height = 60.0 * self.scale;
        Bounds::new(
            panel.x + self.button_padding[0],
            panel.y + panel.height - self.button_padding[2] - (index + 1) as f32 * height,
            280.0 * self.scale,
            height,
        )
    }

    pub(super) fn add_pane(&self) -> Bounds {
        let pane = self.pane();
        let [left, right, top, bottom] = self.button_padding;
        let width = 390.0 * self.scale;
        let height = pane.height.min(self.height * 0.8);
        Bounds::new(
            pane.x + (pane.width - width + left - right) * 0.5,
            pane.y + (pane.height - height) * 0.5 + bottom,
            width,
            height - top - bottom,
        )
    }

    pub(super) fn search_bounds(&self) -> Bounds {
        let pane = self.add_pane();
        let icon = self.zoom_size + 8.0 * self.scale;
        let style = &self.field_style;
        let mut height = self.line_height.max(self.zoom_size);
        for bg in [
            &style.background,
            &style.focused_background,
            &style.disabled_background,
        ]
        .into_iter()
        .flatten()
        {
            height = height
                .max(self.line_height + bg.top + bg.bottom)
                .max(bg.min_height);
        }
        Bounds::new(
            pane.x + icon,
            pane.y + pane.height - height,
            pane.width - icon,
            height,
        )
    }

    pub(super) fn catalog_bounds(&self) -> Bounds {
        let pane = self.add_pane();
        Bounds::new(
            pane.x,
            pane.y,
            pane.width,
            self.search_bounds().y - 4.0 * self.scale - pane.y,
        )
    }

    pub(super) fn prompt(&self) -> Bounds {
        let s = self.scale;
        let [left, right, top, bottom] = self.window_padding;
        let (width, height) = if matches!(self.page, Page::Clear) {
            (
                514.0 * s,
                89.0 * s + self.line_height + self.confirm_text_height,
            )
        } else {
            (412.0 * s, 144.0 * s + self.line_height * 2.0)
        };
        let width = width + left + right;
        let height = height + top + bottom;
        Bounds::new(
            (self.width - width) * 0.5,
            (self.height - height) * 0.5,
            width,
            height,
        )
    }

    pub(super) fn name_bounds(&self) -> Bounds {
        let content = self.inner(self.prompt());
        let s = self.scale;
        Bounds::new(
            content.x + content.width * 0.5 - 200.0 * s,
            content.y + 74.0 * s,
            400.0 * s,
            50.0 * s,
        )
    }

    pub(super) fn prompt_button(&self, accept: bool) -> Bounds {
        let content = self.inner(self.prompt());
        let s = self.scale;
        let (width, pad) = if matches!(self.page, Page::Clear) {
            (200.0, 2.0)
        } else {
            (120.0, 4.0)
        };
        let x = if accept { pad } else { -width - pad };
        Bounds::new(
            content.x + content.width * 0.5 + x * s,
            content.y + (3.0 + pad) * s,
            width * s,
            54.0 * s,
        )
    }

    pub(super) fn panel(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        bounds: Bounds,
        title: Option<&str>,
    ) {
        let style = styles.get("defaultDialog");
        let s = self.scale;
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, self.screen(), s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, bounds, s, 1.0);
        if let Some(title) = title {
            let content = self.inner(bounds);
            let top = content.y + content.height;
            list.color = Pal::ACCENT;
            list.text(
                title,
                [
                    content.x + content.width * 0.5,
                    top - self.line_height * 0.5,
                ],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(
                content.x + 4.0 * s,
                top - self.line_height - 7.0 * s,
                content.width - 8.0 * s,
                3.0 * s,
            );
        }
    }

    pub(super) fn button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        hit: Hit,
        text: &str,
        icon: Option<&str>,
        bounds: Bounds,
        active: bool,
        disabled: bool,
    ) {
        let s = self.scale;
        let flat = matches!(
            hit,
            Hit::Rename | Hit::Clear | Hit::Copy | Hit::Paste | Hit::Restart
        );
        let style = styles.get(if flat { "flatt" } else { "defaultt" });
        let over = active && bounds.contains(self.pointer[0], self.pointer[1]);
        let state = if disabled && !flat {
            "disabled"
        } else if over && self.pressed == Some(hit) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        style.drawable(state).unwrap().draw(list, bounds, s, 1.0);
        let [left, right, top, bottom] = if flat {
            [12.0 * s, 0.0, 0.0, 0.0]
        } else {
            self.button_padding
        };
        let mut x = bounds.x + left;
        let y = bounds.y + (bounds.height + bottom - top) * 0.5;
        if let Some(icon) = icon {
            let glyph = icon_code(icon).unwrap();
            let font = icon_font(icon);
            let size = assets.glyph_min_size(glyph, font);
            list.color = WHITE;
            icon_draw::centered_font(list, glyph, font, [x + size * 0.5, y]);
            x += size;
        }
        let width = bounds.x + bounds.width - right - x;
        list.color = style
            .color(if disabled {
                "disabledFontColor"
            } else {
                "fontColor"
            })
            .unwrap();
        list.text_wrapped(
            text,
            [x + width * 0.5, y],
            width,
            s,
            align::CENTER,
            FontKind::Default,
        );
    }
}
