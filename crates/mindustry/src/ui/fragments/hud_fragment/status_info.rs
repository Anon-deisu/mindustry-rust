// Source: core/src/mindustry/ui/fragments/HudFragment.java
// addInfoTable's status row and overlaymarker's FPS/ping table.
use super::HudFragment;
use crate::{
    ContentId,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    core::Logic,
    entities::Unit,
    graphics::draw::{DrawList, FontKind, RegionSource, align},
    ui::{
        Bundle,
        border_image::BorderImage,
        element::{Bounds, TextMetrics, WHITE},
        format::format_time,
    },
};
use std::collections::HashSet;

pub enum HudMemory {
    Single(u64),
    Android { java: u64, native: u64 },
}

#[derive(Default)]
pub(super) struct StatusInfo {
    pub(super) payloads: Bounds,
    applied: HashSet<ContentId>,
    effects: Vec<ContentId>,
    targets: Vec<TooltipTarget>,
}

impl StatusInfo {
    pub(super) fn reset(&mut self) {
        self.payloads = Bounds::default();
        self.clear_effects();
    }

    fn clear_effects(&mut self) {
        self.applied.clear();
        self.effects.clear();
        for target in self.targets.drain(..) {
            target.tooltip.set_attached(false);
        }
    }

    pub(super) fn status_hit(&self, [x, y]: [f32; 2]) -> bool {
        self.targets
            .iter()
            .any(|target| target.bounds.contains(x, y))
    }

    pub(super) fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.payloads.contains(point[0], point[1]) || self.status_hit(point)
    }

    pub(super) fn draw(
        &mut self,
        list: &mut DrawList,
        logic: &Logic,
        unit: Option<&Unit>,
        atlas: &impl RegionSource,
        [left, top]: [f32; 2],
        scale: f32,
    ) {
        let Some(unit) = unit else {
            self.clear_effects();
            return;
        };
        // Keep the same actors while durations change. Only a change to the
        // actual status bit set rebuilds the table, in content registry order.
        if &self.applied != unit.status_bits() {
            self.clear_effects();
            self.applied.clone_from(unit.status_bits());
            for effect in &logic.units.status_effects {
                if self.applied.contains(&effect.id)
                    && effect
                        .ui_icon
                        .as_ref()
                        .is_some_and(|icon| atlas.is_found(icon))
                {
                    self.effects.push(effect.id);
                    self.targets.push(TooltipTarget {
                        bounds: Bounds::default(),
                        tooltip: Tooltip::label("", FontKind::Outline, None, 0.0),
                    });
                }
            }
        }
        let side = 32.0 * scale;
        let bottom = top - self.payloads.height - side;
        list.color = WHITE;
        for (index, (&id, target)) in self.effects.iter().zip(&mut self.targets).enumerate() {
            let effect = &logic.units.status_effects[id as usize];
            let icon = effect.ui_icon.as_ref().unwrap();
            let x = left + index as f32 * side;
            target.bounds = Bounds::new(x, bottom, side, side);
            let image = BorderImage::fitted(target.bounds, icon.width, icon.height);
            list.sprite(
                &icon.name,
                image.x + image.width / 2.0,
                image.y + image.height / 2.0,
                image.width,
                image.height,
                0.0,
            );
            let time = unit.get_duration(id);
            let duration = if time >= f32::MAX {
                "∞".to_owned()
            } else {
                format_time(time)
            };
            target
                .tooltip
                .set_text(format!("{} [lightgray]{duration}", effect.localized_name));
        }
    }
}

impl HudFragment {
    pub fn status_tooltip_targets(&self) -> &[TooltipTarget] {
        &self.status_info.targets
    }

    pub fn draw_fps(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        fps: i32,
        memory: Option<HudMemory>,
        network: Option<(i32, i32)>,
    ) {
        // There is no cont.row() after cont.stack: FPS sits immediately
        // to the right of the waves/editor stack, not below its 123px spacer.
        let skip = self.skip_bounds();
        let margin = 4.0 * self.scale;
        let x = skip.x + skip.width + margin;
        let mut top = skip.y + skip.height - margin;
        list.color = WHITE;
        let mut row = |text: &str| {
            let height = metrics.wrapped_height(text, FontKind::Outline, self.scale, 0.0);
            list.text(
                text,
                [x, top - height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            top -= height;
        };
        let formats = &mut self.formats;
        row(formats.fps.get(fps, bundle));
        let mb = |bytes: u64| (bytes / 1024 / 1024) as i32;
        match memory {
            Some(HudMemory::Single(bytes)) => row(formats.memory.get(mb(bytes), bundle)),
            Some(HudMemory::Android { java, native }) => {
                row(formats.memory_native.get_two(mb(java), mb(native), bundle))
            }
            None => {}
        }
        if let Some((ping, tps)) = network {
            row(formats.ping.get(ping, bundle));
            row(formats.tps.get(if tps == -1 { 60 } else { tps }, bundle));
        }
        list.reset();
    }
}
