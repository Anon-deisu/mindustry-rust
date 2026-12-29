// Source: core/src/mindustry/editor/data/{AssetView,MapAssetsDialog,MapAudioView,MapContentView}.java
// Source: Arc/arc-core/src/arc/scene/ui/{Slider,ProgressBar}.java
use super::*;

#[derive(Default)]
pub(super) struct SliderGeometry {
    left: f32,
    right: f32,
    knob: f32,
}

impl SliderGeometry {
    fn layout(&mut self, assets: &impl MenuAssetSource, scale: f32) {
        let [left, right, ..] = assets.drawable_padding("slider-back");
        self.left = left * scale;
        self.right = right * scale;
        self.knob = assets.region("slider-knob-down").width * scale;
    }

    fn value(raw: f32, length: f32) -> f32 {
        ((raw / 0.1).round() * 0.1).clamp(0.0, length)
    }

    pub(super) fn seek(&self, bounds: Bounds, x: f32, length: f32) -> f32 {
        let position = x - bounds.x - self.left - self.knob * 0.5;
        let width = bounds.width - self.left - self.right - self.knob;
        Self::value(length * position / width, length)
    }
}

impl MapAssetsDialog {
    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        &self.tooltips.targets
    }

    pub fn scroll_horizontal(&mut self, amount: f32) {
        if let Some(scroll) = self.active_scroll() {
            scroll.wheel(amount, 0.0);
        }
    }

    pub(super) fn active_scroll(&mut self) -> Option<&mut ScrollPane> {
        match self.page {
            Page::Main => Some(&mut self.scroll),
            Page::Text { .. } | Page::Image { .. } | Page::Imports(_) => Some(&mut self.details),
            _ => None,
        }
    }

    pub(super) fn pane(&self) -> Bounds {
        if self.page == Page::Main {
            self.scroll.area
        } else {
            self.details.area
        }
    }

    pub(super) fn asset_width(&self) -> f32 {
        if self.mobile { 390.0 } else { 450.0 }
    }

    pub(super) fn row_width(&self) -> f32 {
        let icons = match self.current_type {
            DataAssetType::Patch | DataAssetType::Bundle => 4,
            DataAssetType::Content => 5,
            DataAssetType::Music | DataAssetType::Sound => 3,
            DataAssetType::Image => unreachable!(),
        };
        (self.asset_width() + icons as f32 * 58.0) * self.frame.scale
    }

    pub(super) fn music_slider(&self, row: Bounds) -> Bounds {
        let s = self.frame.scale;
        let width = self.asset_width() * s;
        let x = row.x + 58.0 * s + width / 2.0;
        Bounds::new(x, row.y + 4.0 * s, width / 2.0 - 10.0 * s, 42.0 * s)
    }

    pub(super) fn footer(&self, index: usize, widths: &[f32]) -> Bounds {
        let s = self.frame.scale;
        let width = widths.iter().sum::<f32>();
        let x = (self.frame.width - width * s) / 2.0 + widths[..index].iter().sum::<f32>() * s;
        let y = if self.page == Page::AddContent {
            self.content_popup().y + 12.0 * s
        } else {
            8.0 * s
        };
        Bounds::new(x, y, widths[index] * s, 64.0 * s)
    }

    pub(super) fn content_popup(&self) -> Bounds {
        self.frame.center(716.0, 342.0)
    }

    pub(super) fn content_name_bounds(&self) -> Bounds {
        let s = self.frame.scale;
        let popup = self.content_popup();
        Bounds::new(
            popup.x + popup.width / 2.0 - 131.0 * s,
            popup.y + popup.height - 130.0 * s,
            400.0 * s,
            50.0 * s,
        )
    }

    pub(super) fn content_type_label(&self) -> Bounds {
        let s = self.frame.scale;
        let name = self.content_name_bounds();
        Bounds::new(name.x - 60.0 * s, name.y - 60.0 * s, 160.0 * s, 50.0 * s)
    }

    pub(super) fn content_type_button(&self, index: usize) -> Bounds {
        let b = self.content_type_label();
        let s = self.frame.scale;
        Bounds::new(
            b.x + b.width + (20.0 + index as f32 * 58.0) * s,
            b.y,
            50.0 * s,
            50.0 * s,
        )
    }

    pub(super) fn layout(
        &mut self,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        delta: f32,
    ) {
        let s = self.frame.scale;
        let style = styles.get("defaultPane");
        if self.page == Page::Main {
            let pane = Bounds::new(
                10.0 * s,
                8.0 * s,
                self.frame.width - 20.0 * s,
                self.frame.height - 144.0 * s,
            );
            let rows = self.rows();
            let width = if self.current_type == DataAssetType::Image {
                rows.iter()
                    .map(|row| row.bounds.x + row.bounds.width - self.table.x)
                    .fold(0.0, f32::max)
            } else {
                self.row_width() + 8.0 * s
            };
            // makeButtonOverlay stacks the buttons on the pane. The table's
            // 70px bottom margin allows its last row to scroll clear of them.
            let height = rows.last().map_or(0.0, |row| {
                self.table.y + self.table.height - row.bounds.y + 4.0 * s
            });
            let size = [width, height + 70.0 * s];
            self.scroll.set_style(style, assets, s);
            self.scroll.act(delta);
            let old_max = self.scroll.max_y();
            self.table = self.scroll.layout(pane, size);
            if old_max != self.scroll.max_y() {
                self.scroll.set_scroll_y(self.scroll.scroll_y());
            }
            if self.current_type == DataAssetType::Music {
                self.slider.layout(assets, s);
            }
            return;
        }

        let pane = Bounds::new(
            10.0 * s,
            82.0 * s,
            self.frame.width - 20.0 * s,
            self.frame.height - 146.0 * s,
        );
        self.details.set_style(style, assets, s);
        self.details.set_scrolling_disabled(true, false);
        self.details.act(delta);
        let measure = |width| match &self.page {
            Page::Text {
                panels, warnings, ..
            } => {
                let pad = if *warnings { 3.0 } else { 5.0 };
                let margin = (pad + 6.0) * s * 2.0;
                panels
                    .iter()
                    .map(|text| {
                        metrics.wrapped_height(text, FontKind::Monospace, s, width - margin)
                            + margin
                    })
                    .sum()
            }
            Page::Imports(text) => {
                metrics.wrapped_height(text, FontKind::Default, s, width - 24.0 * s) + 24.0 * s
            }
            Page::Image { text, .. } => {
                let size = (self.frame.height * 0.8 - 124.0 * s).min(pane.height - 120.0 * s);
                size + metrics.wrapped_height(text, FontKind::Default, s, width - 24.0 * s)
                    + 24.0 * s
            }
            _ => 0.0,
        };
        let height = measure(pane.width);
        self.detail_table = self.details.layout(pane, [pane.width, height]);
        if self.details.area.width != pane.width {
            let width = self.details.area.width;
            self.detail_table = self.details.layout(pane, [width, measure(width)]);
        }
    }

    pub(super) fn draw_music_slider(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        audio: &MapAudioView,
        row: Bounds,
    ) {
        let s = self.frame.scale;
        let b = self.music_slider(row);
        let style = styles.get("defaultSlider");
        style.drawable("background").unwrap().draw(list, b, s, 1.0);
        let (state, region) = if self.dragging_audio.as_ref() == Some(&audio.asset) {
            ("knobDown", "slider-knob-down")
        } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            ("knobOver", "slider-knob-over")
        } else {
            ("knob", "slider-knob")
        };
        let knob = assets.region(region);
        let width = knob.width * s;
        let height = knob.height * s;
        let position = SliderGeometry::value(audio.position, audio.length);
        let offset = if audio.length == 0.0 {
            0.0
        } else {
            (b.width - width) * position / audio.length
        };
        style.drawable(state).unwrap().draw(
            list,
            Bounds::new(
                (b.x + offset).round(),
                (b.y + (b.height - height) / 2.0).round(),
                width.round(),
                height.round(),
            ),
            s,
            1.0,
        );
        list.color = WHITE;
        list.text(
            crate::ui::format::format_time(position * 60.0),
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Outline,
        );
    }
}
