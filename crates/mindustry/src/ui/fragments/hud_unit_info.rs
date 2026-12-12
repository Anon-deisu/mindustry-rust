// Source: core/src/mindustry/ui/fragments/HudFragment.java:addInfoTable
// Source: core/src/mindustry/entities/comp/PayloadComp.java:contentInfo
use std::collections::HashSet;

use crate::{
    ContentId, EntityId,
    arc::{
        graphics::Color,
        scene::ui::tooltip::{Tooltip, TooltipStyle, TooltipTarget},
    },
    core::Logic,
    entities::Unit,
    graphics::{
        Layer,
        draw::{DrawList, FontKind, RegionSource, TextureRegion},
    },
    ui::{
        element::{Bounds, WHITE},
        format::format_time,
        styles::Drawable,
    },
    world::blocks::payloads::Payload,
};

struct InfoIcon {
    region: TextureRegion,
    bounds: Bounds,
}

/// PayloadComp.contentInfo shared by the wave HUD and UnitType.display.
/// The owning table decides when its children act; a hidden HUD row retains
/// its old images and preferred height while the visible unit hover row clears.
pub struct PayloadContentInfo {
    used: f32,
    icons: Vec<InfoIcon>,
}

impl Default for PayloadContentInfo {
    fn default() -> Self {
        Self {
            used: -1.0,
            icons: Vec::new(),
        }
    }
}

impl PayloadContentInfo {
    pub fn update(&mut self, logic: &Logic, unit: &Unit) {
        let used = unit.payload_used(&logic.world, &logic.units);
        if self.used == used {
            return;
        }
        self.icons = unit
            .payloads
            .iter()
            .map(|payload| {
                let region = match &*payload.borrow() {
                    Payload::Build(payload) => {
                        let building = logic.world.resolve_building_ref_with_detached(
                            &logic.units, &payload.build, &[], &[unit], &[],
                        );
                        logic.world.resolve_block(&building.block)
                            .full_icon.as_ref().unwrap().clone()
                    }
                    Payload::Unit(payload) => {
                        let carried = logic.units.resolve_ref(&logic.world, &payload.unit, Some(unit));
                        logic.units.resolve_unit_type(carried.type_ref())
                            .full_icon.as_ref().unwrap().clone()
                    }
                };
                InfoIcon {
                    region,
                    bounds: Bounds::default(),
                }
            })
            .collect();
        self.used = used;
    }

    pub fn invalidate(&mut self) {
        self.used = -1.0;
    }

    pub fn height(&self, item_size: f32, scale: f32) -> f32 {
        if self.icons.is_empty() {
            0.0
        } else {
            item_size * scale
        }
    }

    pub fn layout(&mut self, top_left: [f32; 2], item_size: f32, width: f32, scale: f32) {
        let count = self.icons.len() as f32;
        if count == 0.0 {
            return;
        }
        let padding = ((width - item_size * count) / count).min(0.0);
        for (index, icon) in self.icons.iter_mut().enumerate() {
            icon.bounds = Bounds::new(
                top_left[0] + index as f32 * (item_size + padding) * scale,
                top_left[1] - item_size * scale,
                item_size * scale,
                item_size * scale,
            );
        }
    }

    pub fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.icons
            .iter()
            .any(|icon| icon.bounds.contains(point[0], point[1]))
    }

    pub fn draw(&self, list: &mut DrawList) {
        list.color = WHITE;
        for icon in &self.icons {
            let bounds = icon.bounds;
            list.sprite(
                &icon.region.name,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                bounds.width,
                bounds.height,
                0.0,
            );
        }
    }
}

struct StatusIcon {
    effect: crate::type_::StatusEffectRef,
    image: InfoIcon,
    tooltip: Tooltip,
}

/// The original wave panel's payload and status rows. Its images are touchable,
/// while the table's empty space and tooltip containers are not.
pub struct HudUnitInfo {
    visible: bool,
    payload_visible: bool,
    payload: PayloadContentInfo,
    applied: HashSet<ContentId>,
    statuses: Vec<StatusIcon>,
}

impl Default for HudUnitInfo {
    fn default() -> Self {
        Self {
            visible: false,
            payload_visible: false,
            payload: PayloadContentInfo::default(),
            applied: HashSet::new(),
            statuses: Vec::new(),
        }
    }
}

impl HudUnitInfo {
    pub fn update(
        &mut self,
        logic: &Logic,
        player_id: EntityId,
        shown: bool,
        regions: &dyn RegionSource,
    ) {
        self.visible = shown && !logic.state.is_menu() && !logic.state.is_editor();
        if !self.visible {
            return;
        }

        let player = logic.players.player(player_id);
        let unit = player.unit(&logic.world, &logic.units);
        let used = unit.map_or(0.0, |unit| unit.payload_used(&logic.world, &logic.units));
        self.payload_visible = used > 0.0;
        if !self.payload_visible {
            // Group.act evaluates visibility before acting children. An empty
            // payload row is hidden, retaining its previous preferred height.
            self.payload.invalidate();
        } else {
            self.payload.update(logic, unit.unwrap());
        }

        let live_unit = unit.filter(|_| !player.dead(&logic.world, &logic.units));
        let applied = live_unit.map(|unit| &unit.applied);
        let changed = applied.map_or(!self.applied.is_empty(), |bits| *bits != self.applied);
        if changed {
            for status in &self.statuses {
                status.tooltip.set_attached(false);
            }
            self.statuses.clear();
            self.applied.clear();
            if let Some(unit) = live_unit {
                self.applied.extend(unit.applied.iter().copied());
                // Content order, not the iteration order of the applied bits.
                for effect in logic.units.status_effects.active() {
                    if !unit.has_effect(&effect.reference()) {
                        continue;
                    }
                    let region = effect.ui_icon.as_ref().unwrap();
                    if !regions.is_found(region) {
                        continue;
                    }
                    self.statuses.push(StatusIcon {
                        effect: effect.reference(),
                        image: InfoIcon {
                            region: region.clone(),
                            bounds: Bounds::default(),
                        },
                        tooltip: Tooltip::styled(
                            "",
                            TooltipStyle {
                                background: Drawable::Tinted("whiteui", Color::CLEAR),
                                font: FontKind::Outline,
                                margin: 0.0,
                            },
                        ),
                    });
                }
            }
        }
        for status in &self.statuses {
            let unit = live_unit.unwrap();
            let duration = unit.get_duration(&status.effect);
            status.tooltip.set_text(format!(
                "{} [lightgray]{}",
                logic.units.status_effects.resolve(&status.effect).localized_name,
                if duration >= f32::MAX {
                    "∞".to_owned()
                } else {
                    format_time(duration)
                },
            ));
        }
    }

    // The info table is the next row of wavesMain, below the measured status row.
    pub(crate) fn layout(&mut self, top: f32, scale: f32) {
        if !self.visible {
            return;
        }
        let payload_height = self.payload.height(16.0, scale);
        self.payload.layout([0.0, top], 16.0, 275.0, scale);
        for (index, status) in self.statuses.iter_mut().enumerate() {
            status.image.bounds = Bounds::new(
                index as f32 * 32.0 * scale,
                top - payload_height - 32.0 * scale,
                32.0 * scale,
                32.0 * scale,
            );
        }
    }

    pub fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.visible
            && ((self.payload_visible && self.payload.has_mouse(point))
                || self
                    .statuses
                    .iter()
                    .any(|status| status.image.bounds.contains(point[0], point[1])))
    }

    pub fn targets(&self) -> Vec<TooltipTarget> {
        if !self.visible {
            return Vec::new();
        }
        self.statuses
            .iter()
            .map(|status| TooltipTarget {
                tooltip: status.tooltip.clone(),
                bounds: status.image.bounds,
            })
            .collect()
    }

    pub fn draw(&self, list: &mut DrawList) {
        if !self.visible {
            return;
        }
        list.z = Layer::MAX + 1.0;
        list.color = WHITE;
        if self.payload_visible {
            self.payload.draw(list);
        }
        for status in &self.statuses {
            let icon = &status.image;
            let bounds = icon.bounds;
            let fit = (bounds.width / icon.region.width).min(bounds.height / icon.region.height);
            list.sprite(
                &icon.region.name,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                icon.region.width * fit,
                icon.region.height * fit,
                0.0,
            );
        }
        list.reset();
    }
}
