// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/entities/comp/LegsComp.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java
//! Original tank, articulated-leg and crawl body passes.
use super::{UnitRenderer, region};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    entities::Unit,
    graphics::{
        DrawList, Drawf, Pal,
        draw::{RegionSource, TextureRegion},
    },
    type_::{UnitEntityKind, UnitType},
};

impl UnitRenderer {
    /// TankComp's original transient state selects the tread animation frame.
    pub(super) fn draw_tank(
        unit: &Unit,
        def: &UnitType,
        world: &crate::core::World,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        Self::apply_chassis_color(unit, def, world, draw);
        let tread = def
            .tread_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        region(draw, tread, unit.x, unit.y, unit.rotation - 90.0);
        if regions.is_found(tread) {
            let frame = (unit.tread_time as i32 % def.tread_frames) as usize;
            for (index, rect) in def.tread_rects.iter().enumerate() {
                let region = &def.tread_regions[index][frame];
                let x_offset = -(rect.x + rect.width / 2.0);
                let y_offset = -(rect.y + rect.height / 2.0);
                for side in [-1.0, 1.0] {
                    let mut offset = Vec2::new(x_offset * side, y_offset);
                    offset.rotate(unit.rotation - 90.0);
                    draw.sprite(
                        &region.name,
                        unit.x + offset.x / 4.0,
                        unit.y + offset.y / 4.0,
                        rect.width / 4.0,
                        // Rust TextureRegion.scale already contains Draw.scl.
                        region.height * region.scale,
                        unit.rotation - 90.0,
                    );
                }
            }
        }
    }

    pub(super) fn draw_legs(
        unit: &Unit,
        def: &UnitType,
        world: &World,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        Self::apply_chassis_color(unit, def, world, draw);
        let mix = draw.mix;
        let state = unit.legs.as_ref().unwrap();
        let foot = def
            .foot_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let upper = def
            .leg_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let lower = def
            .leg_base_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let joint = def
            .joint_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let base_joint = def
            .base_joint_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let base = def
            .base_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let shadow_size = foot.width * foot.scale * 1.5;
        let rotation = state.base_rotation;
        let inverse_drown = 1.0 - unit.drown_time;
        let foot_found = regions.is_found(foot);
        if foot_found {
            for leg in &state.legs {
                let base = leg.base.get();
                Drawf::shadow(draw, base.x, base.y, shadow_size, inverse_drown);
            }
        }
        for j in (0..state.legs.len()).rev() {
            let i = if j % 2 == 0 {
                j / 2
            } else {
                state.legs.len() - 1 - j / 2
            };
            let leg = &state.legs[i];
            let leg_base = leg.base.get();
            let leg_joint = leg.joint.get();
            let flip = i as f32 >= state.legs.len() as f32 / 2.0;
            let flips = if flip { 1.0 } else { -1.0 };
            let mut position = state.leg_offset(i, def);
            position.add_xy(unit.x, unit.y);
            let mut extension = leg_base;
            extension.sub(leg_joint).inv().set_length(def.leg_extension);
            let foot_angle = Angles::angle_between(position.x, position.y, leg_base.x, leg_base.y);
            if foot_found && leg.moving && def.shadow_elevation > 0.0 {
                let scale = def.shadow_elevation * inverse_drown;
                let elevation = Mathf::slope(1.0 - leg.stage) * scale;
                draw.color = Pal::SHADOW;
                region(
                    draw,
                    foot,
                    leg_base.x + UnitType::SHADOW_TX * elevation,
                    leg_base.y + UnitType::SHADOW_TY * elevation,
                    foot_angle,
                );
                draw.color = Color::WHITE;
            }
            draw.mix = mix;
            if foot_found {
                region(draw, foot, leg_base.x, leg_base.y, foot_angle);
            }
            let extended_joint = Vec2::new(leg_joint.x + extension.x, leg_joint.y + extension.y);
            if def.leg_base_under {
                draw.stroke = lower.height * upper.scale * flips;
                textured_line(draw, lower, extended_joint, leg_base);
                draw.stroke = upper.height * upper.scale * flips;
                textured_line(draw, upper, position, leg_joint);
            } else {
                draw.stroke = upper.height * upper.scale * flips;
                textured_line(draw, upper, position, leg_joint);
                draw.stroke = lower.height * upper.scale * flips;
                textured_line(draw, lower, extended_joint, leg_base);
            }
            if regions.is_found(joint) {
                region(draw, joint, leg_joint.x, leg_joint.y, 0.0);
            }
        }
        if regions.is_found(base_joint) {
            for j in (0..state.legs.len()).rev() {
                let i = if j % 2 == 0 {
                    j / 2
                } else {
                    state.legs.len() - 1 - j / 2
                };
                let mut position = state.leg_offset(i, def);
                position.add_xy(unit.x, unit.y);
                region(draw, base_joint, position.x, position.y, rotation);
            }
        }
        if regions.is_found(base) {
            region(draw, base, unit.x, unit.y, rotation - 90.0);
        }
        draw.reset();
    }

    /// `head_crawl_time` comes from the canonical referenced Segment head. None
    /// is the source's missing/non-Crawlc head branch, which uses this unit.
    pub(super) fn draw_crawl(
        unit: &Unit,
        def: &UnitType,
        world: &World,
        head_crawl_time: Option<f32>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
    ) {
        Self::apply_chassis_color(unit, def, world, draw);
        let crawl = unit.crawl.as_ref().unwrap();
        let crawl_time = match (unit.entity_kind, head_crawl_time) {
            (UnitEntityKind::Segment, Some(head_time)) => {
                head_time + unit.segment_index as f32 * def.segment_phase * def.segments as f32
            }
            _ => crawl.crawl_time,
        };
        for pass in 0..2 {
            let segments = if pass == 0 {
                &def.segment_outline_regions
            } else {
                &def.segment_regions
            };
            for i in 0..def.segments as usize {
                let translation = Mathf::sin_scaled(
                    crawl_time + i as f32 * def.segment_phase,
                    def.segment_scl,
                    def.segment_mag,
                );
                let rotation = Mathf::slerp(
                    crawl.segment_rot,
                    unit.rotation,
                    i as f32 / (def.segments - 1) as f32,
                );
                let x = unit.x + Angles::trnsx(rotation, translation);
                let y = unit.y + Angles::trnsy(rotation, translation);
                region(draw, &segments[i], x, y, rotation - 90.0);
                if def.draw_cell && pass != 0 && regions.is_found(&def.segment_cell_regions[i]) {
                    draw.color = Self::cell_color(unit, time);
                    region(draw, &def.segment_cell_regions[i], x, y, rotation - 90.0);
                    draw.reset();
                }
            }
        }
    }
}

/// Lines.line(region, ..., false), including signed stroke and Fill.quad UVs.
fn textured_line(draw: &mut DrawList, region: &TextureRegion, from: Vec2, to: Vec2) {
    let half_stroke = draw.stroke / 2.0;
    let length = Mathf::len(to.x - from.x, to.y - from.y);
    let dx = (to.x - from.x) / length * half_stroke;
    let dy = (to.y - from.y) / length * half_stroke;
    // TexturedQuad starts at (u,v2), while Arc Fill.quad starts at (u,v).
    draw.textured_quad(
        &region.name,
        [
            [from.x + dy, from.y - dx],
            [to.x + dy, to.y - dx],
            [to.x - dy, to.y + dx],
            [from.x - dy, from.y + dx],
        ],
        [draw.color; 4],
    );
}
