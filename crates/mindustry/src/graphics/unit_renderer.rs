// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/type/Weapon.java
//! Shared unit drawing with the original Mech, Tank, Legs and Crawl phases.
mod chassis;

use super::{
    DrawList, Drawf, Layer, Pal,
    draw::{BlendMode, RegionSource, TextureRegion},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    entities::{comp::unit_comp::Unit, part::PartParams, units::weapon_mount::WeaponMount},
    game::Team,
    type_::{UnitEntityKind, UnitType, Weapon},
};

/// Read-only world/configuration inputs used while the canonical current Unit
/// is mutably borrowed for beam state and source-defined Mech body translation.
#[derive(Clone, Copy)]
pub struct UnitDrawContext<'a> {
    pub world: &'a World,
    pub rules: &'a crate::game::Rules,
    pub units: &'a crate::entities::UnitWorld,
    pub lod: &'a super::Lod,
    pub editor: bool,
    pub time: f32,
    pub delta: f32,
    pub linear: bool,
    pub pixelate: bool,
    pub ui_scale: f32,
    pub unit_laser_opacity: f32,
    pub animate_shields: bool,
}

pub struct UnitRenderer;
impl UnitRenderer {
    /// UnitType.draw's chassis and shared phases. The translation affects the one
    /// live Unit for its body/weapons/abilities, then is undone as in the source.
    pub fn draw(
        unit: &mut Unit,
        def: &UnitType,
        context: &UnitDrawContext<'_>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if let Some((z, offset)) = Self::draw_before_payload(unit, def, context, regions, draw) {
            Self::draw_after_payload(unit, def, context, regions, draw, z, offset);
        }
    }
    /// Generated entity draw methods run UnitComp before WaterMoveComp. A
    /// carried UnitPayload calls UnitType.draw directly and skips this phase.
    pub fn draw_components(
        unit: &mut Unit,
        def: &UnitType,
        context: &UnitDrawContext<'_>,
        draw: &mut DrawList,
    ) {
        if let Some(mut water) = unit.water_move.take() {
            water.draw(unit, def, context.world, draw, context.delta);
            unit.water_move = Some(water);
        }
    }
    /// Uses the same source phases as ordinary rendering, with the original
    /// Payloadc callback before soft shadow/body. The mutable backend is only
    /// borrowed by the callback during this phase, so no texture/state aliasing.
    pub fn draw_with_payload<R: RegionSource>(
        unit: &mut Unit,
        def: &UnitType,
        context: &UnitDrawContext<'_>,
        regions: &mut R,
        draw: &mut DrawList,
        draw_payload: &mut impl FnMut(&mut Unit, &mut R, &mut DrawList),
    ) {
        if let Some((z, offset)) = Self::draw_before_payload(unit, def, context, regions, draw) {
            draw.z = (z - 0.01).min(Layer::BULLET - 1.0);
            draw_payload(unit, regions, draw);
            Self::draw_after_payload(unit, def, context, regions, draw, z, offset);
        }
    }
    pub(crate) fn draw_before_payload(
        unit: &mut Unit,
        def: &UnitType,
        context: &UnitDrawContext<'_>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> Option<(f32, Vec2)> {
        if unit.hidden_in_fog {
            return None;
        }
        if unit.added && def.build_speed > 0.0 && def.draw_build_beam {
            let focus = def.build_beam_offset + Mathf::absin(context.time, 3.0, 0.6);
            unit.draw_building_beam(
                unit.x + Angles::trnsx(unit.rotation, focus),
                unit.y + Angles::trnsy(unit.rotation, focus),
                def,
                context.world,
                context.rules,
                context.editor,
                context.time,
                context.animate_shields,
                draw,
            );
        }
        if unit.added
            && def.draw_mine_beam
            && unit.mining(def, context.world, context.rules, context.editor)
        {
            let focus = def.mine_beam_offset + Mathf::absin(context.time, 1.1, 0.5);
            Self::draw_mining_beam(
                unit,
                def,
                context.world,
                context.rules,
                context.editor,
                context.time,
                context.unit_laser_opacity,
                regions,
                draw,
                context.lod,
                unit.x + Angles::trnsx(unit.rotation, focus),
                unit.y + Angles::trnsy(unit.rotation, focus),
            );
        }
        let z = Self::layer(unit, def, draw.z);
        if unit.added && (unit.is_flying() || def.shadow_elevation > 0.0) {
            draw.z = Layer::DARKNESS.min(z - 1.0);
            Self::draw_shadow(unit, def, context.world, regions, draw, context.delta);
        }
        draw.z = z - 0.02;
        let offset = if unit.is_mech {
            Self::draw_mech(unit, def, context.world, draw);
            Self::mech_offset(unit, def)
        } else {
            Vec2::ZERO
        };
        unit.x += offset.x;
        unit.y += offset.y;
        if unit.entity_kind == UnitEntityKind::Tank {
            Self::draw_tank(unit, def, context.world, regions, draw);
        }
        if unit.legs.is_some() && unit.added {
            Self::draw_legs(unit, def, context.world, regions, draw);
        }
        Some((z, offset))
    }
    pub(crate) fn draw_after_payload(
        unit: &mut Unit,
        def: &UnitType,
        context: &UnitDrawContext<'_>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        z: f32,
        offset: Vec2,
    ) {
        Self::draw_body_shadow(unit, def, regions, draw, context.linear, z);
        if unit.crawl.is_some() {
            if !unit.added {
                unit.crawl.as_mut().unwrap().segment_rot = unit.rotation;
            }
            let head_crawl_time = if unit.entity_kind == UnitEntityKind::Segment {
                unit.head_segment.as_ref().and_then(|reference| {
                    context.units.resolve_ref(context.world, reference, Some(unit))
                        .crawl.as_ref().map(|crawl| crawl.crawl_time)
                })
            } else {
                None
            };
            Self::draw_crawl(
                unit,
                def,
                context.world,
                head_crawl_time,
                regions,
                draw,
                context.time,
            );
        }
        Self::draw_body_prefix(unit, def, regions, draw, z);
        if def.trail_length > 0 && !def.naval && (unit.is_flying() || !def.use_engine_elevation) {
            Self::draw_trail(unit, def, draw, context.time);
        }
        Self::draw_body_suffix(unit, def, regions, draw, context.time, z);
        Self::draw_weapons(
            unit,
            def,
            context.world,
            context.units,
            context.rules,
            context.editor,
            context.time,
            context.unit_laser_opacity,
            context.animate_shields,
            regions,
            draw,
            context.lod,
        );
        if def.draw_items {
            Self::draw_items(
                unit,
                def,
                context.world,
                draw,
                context.time,
                context.pixelate,
                context.ui_scale,
            );
        }
        if unit.added && context.rules.unit_light && def.light_radius > 0.0 {
            Drawf::light_circle(
                draw,
                unit.x,
                unit.y,
                def.light_radius,
                def.light_color,
                def.light_opacity,
            );
        }
        if unit.shield_comp.shield_alpha > 0.0 && def.draw_shields {
            Self::draw_shield(unit, def, draw);
        }
        Self::draw_parts(unit, def, regions, draw, context.time);
        Self::draw_abilities(
            unit,
            def,
            draw,
            context.animate_shields,
            context.time,
            regions,
        );
        unit.x -= offset.x;
        unit.y -= offset.y;
        draw.reset();
    }
    /// The single UnitType.drawMiningBeam implementation, also called by
    /// MineWeapon after it calculates its original mounted muzzle position.
    pub fn draw_mining_beam(
        unit: &Unit,
        def: &UnitType,
        world: &World,
        rules: &crate::game::Rules,
        editor: bool,
        time: f32,
        opacity: f32,
        _regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &super::Lod,
        px: f32,
        py: f32,
    ) {
        if !unit.mining(def, world, rules, editor) {
            return;
        }
        let tile = world.tile_at(unit.mine_tile.unwrap()).unwrap();
        let x = tile.worldx();
        let y = tile.worldy();
        let ex = x + Mathf::sin_scaled(time + 48.0, 12.0, 1.0);
        let ey = y + Mathf::sin_scaled(time + 48.0, 14.0, 1.0);
        draw.z = Layer::FLYING_UNIT + 0.1;
        draw.color = Color::LIGHT_GRAY;
        draw.color
            .lerp(Color::WHITE, 0.7 + Mathf::absin(time, 0.5, 0.3));
        draw.color.a = opacity;
        Drawf::laser_edge(
            draw,
            def.mine_laser_region
                .as_ref()
                .expect("UnitType regions loaded before rendering"),
            def.mine_laser_end_region
                .as_ref()
                .expect("UnitType regions loaded before rendering"),
            px,
            py,
            ex,
            ey,
            0.75,
            lod,
        );
        if unit.local {
            draw.stroke = 1.0;
            draw.color = Pal::ACCENT;
            let radius = 4.0 * Mathf::sqrt(2.0);
            super::drawf::line_poly(draw, x, y, 4, radius, time);
        }
        draw.color = Color::WHITE;
    }
    fn layer(unit: &Unit, def: &UnitType, current: f32) -> f32 {
        if !unit.added {
            current
        } else if unit.elevation > 0.5 || (def.flying && unit.dead) {
            def.flying_layer
        } else if unit.entity_kind == UnitEntityKind::Segment {
            def.ground_layer
                + unit.segment_index as f32 / 4000.0
                    * if def.segment_layer_order { 1.0 } else { -1.0 }
                + if def.segment_layer_order { 0.0 } else { 0.01 }
        } else {
            def.ground_layer + (def.hit_size / 4000.0).clamp(0.0, 0.01)
        }
    }
    pub fn mech_offset(unit: &Unit, def: &UnitType) -> Vec2 {
        let walk = unit.walk_extend(def, true);
        let side = Mathf::sin_scaled(walk, 2.0 / std::f32::consts::PI, 1.0)
            * def.mech_side_sway
            * (1.0 - unit.elevation);
        let front = Mathf::sin_scaled(walk, 1.0 / std::f32::consts::PI, 1.0)
            * def.mech_front_sway
            * (1.0 - unit.elevation);
        Vec2::new(
            Angles::trnsx_xy(unit.base_rotation, 0.0, side)
                + Angles::trnsx_xy(unit.base_rotation + 90.0, 0.0, front),
            Angles::trnsy_xy(unit.base_rotation, 0.0, side)
                + Angles::trnsy_xy(unit.base_rotation + 90.0, 0.0, front),
        )
    }
    pub fn draw_mech(unit: &Unit, def: &UnitType, world: &World, draw: &mut DrawList) {
        draw.reset();
        let elevation = unit.elevation;
        let sin = Mathf::sin_scaled(unit.walk_extend(def, true), 2.0 / std::f32::consts::PI, 1.0)
            * (1.0 - elevation);
        let extension = unit.walk_extend(def, false) * (1.0 - elevation);
        let boost = elevation * 2.0;
        let floor = if unit.is_flying() {
            world.block_ref(crate::content::Blocks::AIR)
        } else {
            world.tile_world(unit.x, unit.y).map_or_else(
                || world.block_ref(crate::content::Blocks::AIR),
                |tile| tile.floor.clone(),
            )
        };
        if world.floor(&floor).unwrap().is_liquid {
            draw.color.lerp(world.resolve_block(&floor).map_color, 0.5);
        }
        let leg = def
            .leg_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        for side in [-1.0, 1.0] {
            let mut color = def.mech_leg_color;
            color.lerp(Color::WHITE, unit.hit_time.clamp(0.0, 1.0));
            let alpha = (side * extension / def.mech_stride)
                .max(0.0)
                .max(unit.hit_time);
            draw.mix = mix_color(color, alpha);
            draw.sprite(
                &leg.name,
                unit.x
                    + Angles::trnsx_xy(unit.base_rotation, extension * side - boost, -boost * side),
                unit.y
                    + Angles::trnsy_xy(unit.base_rotation, extension * side - boost, -boost * side),
                leg.width * leg.scale * side,
                leg.height * leg.scale * (1.0 - (-sin * side).max(0.0) * 0.5),
                unit.base_rotation - 90.0 + 35.0 * side * elevation,
            );
        }
        draw.mix = mix_color(Color::WHITE, unit.hit_time);
        draw.color = Color::WHITE;
        if let Some(floor) = &unit.last_drown_floor {
            let mut color = world.resolve_block(floor).map_color;
            color.mul(0.83);
            draw.color.lerp(color, unit.drown_time * 0.9);
        }
        region(
            draw,
            def.base_region
                .as_ref()
                .expect("UnitType regions loaded before rendering"),
            unit.x,
            unit.y,
            unit.base_rotation - 90.0,
        );
        draw.mix = Color::CLEAR;
    }
    /// Original Weapon.draw followed immediately by its subclass override.
    /// Each array and mount stays attached to its original owner while its
    /// handle is borrowed for the non-callback draw-command phase.
    pub fn draw_weapons(
        unit: &mut Unit,
        def: &UnitType,
        world: &World,
        units: &crate::entities::UnitWorld,
        rules: &crate::game::Rules,
        editor: bool,
        time: f32,
        unit_laser_opacity: f32,
        animate_shields: bool,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &super::Lod,
    ) {
        use crate::{
            entities::units::weapon_mount::WeaponTargetRef,
            type_::{weapon::WeaponBehavior, weapons::repair_beam_weapon::HealBeamTarget},
        };
        if unit.hidden_in_fog {
            return;
        }
        Self::apply_color(unit, def, draw);
        let mounts = unit.mounts.clone();
        for mount_ref in &mounts {
            let weapon_ref = mount_ref.borrow().weapon.clone();
            {
                let mount = mount_ref.borrow();
                let weapon = weapon_ref.borrow();
                Self::draw_weapon(unit, def, &weapon, &mount, regions, draw, time);
            }
            let weapon = weapon_ref.borrow();
            let mut mount = mount_ref.borrow_mut();
            match &weapon.behavior {
                WeaponBehavior::Base
                | WeaponBehavior::PointDefense(_)
                | WeaponBehavior::PointDefenseBullet(_) => {}
                WeaponBehavior::RepairBeam(repair) => {
                    let target = if unit.can_shoot(def) && !weapon.controllable {
                        mount.target.as_ref().and_then(|target| match target {
                        WeaponTargetRef::Unit(reference) => {
                            let target = units.resolve_ref(world, reference, Some(unit));
                            Some(HealBeamTarget {
                                id: target.id,
                                x: target.x,
                                y: target.y,
                                hit_size: target.hit_size,
                                rotation: target.rotation,
                            })
                        }
                        WeaponTargetRef::Building(reference) => {
                            let target = world.resolve_building_ref_with_detached(
                                units, reference, &[], &[unit], &[],
                            );
                            Some(HealBeamTarget {
                                id: target.id,
                                x: target.x,
                                y: target.y,
                                hit_size: world.resolve_block(&world.resolve_tile(target.tile_ref()).block).size as f32 * 8.0,
                                rotation: 0.0,
                            })
                        }
                        WeaponTargetRef::Bullet(_) | WeaponTargetRef::Position(_) => None,
                        })
                    } else {
                        None
                    };
                    repair.draw(&weapon, unit, &mut mount, def, target, time, regions, draw, lod);
                }
                WeaponBehavior::Mine(mine) => mine.draw(
                    &weapon,
                    unit,
                    &mount,
                    def,
                    world,
                    rules,
                    editor,
                    time,
                    unit_laser_opacity,
                    regions,
                    draw,
                    lod,
                ),
                WeaponBehavior::Build(build) => build.draw(
                    &weapon,
                    unit,
                    &mount,
                    def,
                    world,
                    rules,
                    editor,
                    time,
                    animate_shields,
                    draw,
                ),
            }
        }
        draw.reset();
    }
    /// UnitType.drawShield delegates to Arc Fill.light's paired-triangle fan.
    pub fn draw_shield(unit: &Unit, def: &UnitType, draw: &mut DrawList) {
        let radius = unit.hit_size * 1.3;
        let sides = 11 + (radius * 0.4) as i32;
        let sides = (sides as f32 / 2.0).ceil() as i32 * 2;
        let mut edge = def
            .shield_color
            .unwrap_or(Team::get(unit.team as i32).color);
        edge.lerp(Color::WHITE, (unit.hit_time / 2.0).clamp(0.0, 1.0));
        edge.a = 0.7 * unit.shield_comp.shield_alpha;
        let space = 360.0 / sides as f32;
        for i in (0..sides).step_by(2) {
            let outer = |offset: i32| {
                [
                    unit.x + Angles::trnsx(space * (i + offset) as f32, radius),
                    unit.y + Angles::trnsy(space * (i + offset) as f32, radius),
                ]
            };
            draw.textured_quad(
                "white",
                [[unit.x, unit.y], outer(0), outer(1), outer(2)],
                [Color::CLEAR, edge, edge, edge],
            );
        }
    }
    pub fn draw_shadow(
        unit: &mut Unit,
        def: &UnitType,
        world: &World,
        _regions: &impl RegionSource,
        draw: &mut DrawList,
        delta: f32,
    ) {
        let e = unit.elevation.min(1.0).max(def.shadow_elevation)
            * def.shadow_elevation_scl
            * (1.0 - unit.drown_time);
        let x = unit.x + UnitType::SHADOW_TX * e;
        let y = unit.y + UnitType::SHADOW_TY * e;
        let floor = world.tile_world(x, y).map_or_else(
            || world.block_ref(crate::content::Blocks::AIR),
            |tile| tile.floor.clone(),
        );
        let dest = if world.floor(&floor).unwrap().can_shadow {
            1.0
        } else {
            0.0
        };
        unit.shadow_alpha = if unit.shadow_alpha < 0.0 {
            dest
        } else {
            Mathf::approach(unit.shadow_alpha, dest, 0.11 * delta)
        };
        draw.color = Color {
            a: Pal::SHADOW.a * unit.shadow_alpha,
            ..Pal::SHADOW
        };
        let shadow = def
            .shadow_region
            .as_ref()
            .expect("UnitType icons loaded before rendering");
        region(draw, shadow, x, y, unit.rotation - 90.0);
        draw.color = Color::WHITE;
    }
    pub fn draw_soft_shadow(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        linear: bool,
        alpha: f32,
    ) {
        Self::draw_soft_shadow_at(
            unit.x,
            unit.y,
            unit.rotation,
            def,
            regions,
            draw,
            linear,
            alpha,
        );
    }
    pub fn draw_soft_shadow_at(
        x: f32,
        y: f32,
        rotation: f32,
        def: &UnitType,
        _regions: &impl RegionSource,
        draw: &mut DrawList,
        _linear: bool,
        alpha: f32,
    ) {
        let body = def
            .region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        let name = &def
            .soft_shadow_region
            .as_ref()
            .expect("UnitType regions loaded before rendering")
            .name;
        let size = body.width.max(body.height) * body.scale * def.soft_shadow_scl * 1.6;
        draw.color = Color {
            a: 0.4 * alpha,
            ..Color::BLACK
        };
        // DrawList.sprite applies Draw.xscl/yscl once at submission.
        draw.sprite(name, x, y, size, size, rotation - 90.0);
        draw.color = Color::WHITE;
    }
    /// UnitType.draw's ordinary flying/payload visual branch, using real mount
    /// positions and engine configuration. Specialized branches remain explicit.
    pub fn draw_flying(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
        linear: bool,
    ) {
        if unit.hidden_in_fog {
            return;
        }
        Self::draw_shared_body(unit, def, regions, draw, time, linear);
        for mount_ref in &unit.mounts {
            let mount = mount_ref.borrow();
            let weapon_ref = mount.weapon.clone();
            let weapon = weapon_ref.borrow();
            Self::draw_weapon(
                unit,
                def,
                &weapon,
                &mount,
                regions,
                draw,
                time,
            );
        }
        Self::draw_parts(unit, def, regions, draw, time);
        draw.reset();
    }
    fn draw_shared_body(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
        linear: bool,
    ) {
        let z = Self::layer(unit, def, draw.z);
        Self::draw_body_shadow(unit, def, regions, draw, linear, z);
        Self::draw_body_prefix(unit, def, regions, draw, z);
        Self::draw_body_suffix(unit, def, regions, draw, time, z);
    }
    fn draw_body_shadow(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        linear: bool,
        z: f32,
    ) {
        draw.z = (z - 0.01).min(Layer::BULLET - 1.0);
        if def.draw_soft_shadow {
            Self::draw_soft_shadow(unit, def, regions, draw, linear, 1.0);
        }
        draw.z = z;
    }
    fn draw_body_prefix(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        z: f32,
    ) {
        if def.draw_body {
            Self::draw_outline(unit, def, regions, draw);
        }
        Self::apply_color(unit, def, draw);
        for mount_ref in &unit.mounts {
            let mount = mount_ref.borrow();
            let weapon_ref = mount.weapon.clone();
            let weapon = weapon_ref.borrow();
            if !weapon.top {
                draw.z = z + weapon.layer_offset;
                Self::draw_weapon_outline(unit, &weapon, &mount, regions, draw);
                draw.z = z;
            }
        }
        draw.reset();
        if def.engine_layer > 0.0 {
            draw.z = def.engine_layer;
        }
    }
    fn draw_body_suffix(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
        z: f32,
    ) {
        Self::draw_engines(unit, def, draw, time);
        draw.z = z;
        if def.draw_body {
            Self::draw_body(unit, def, regions, draw);
        }
        if def.draw_cell && unit.crawl.is_none() {
            Self::draw_cell(unit, def, regions, draw, time);
        }
    }
    fn draw_parts(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
    ) {
        for part in &def.parts {
            let mut params = if part.weapon_index >= 0 {
                unit.mounts
                    .get(part.weapon_index as usize)
                    .map(|mount_ref| {
                        let mount = mount_ref.borrow();
                        let weapon_ref = mount.weapon.clone();
                        let weapon = weapon_ref.borrow();
                        part_params(
                            unit,
                            &weapon,
                            &mount,
                            unit.x,
                            unit.y,
                            unit.rotation,
                        )
                    })
                    .unwrap_or(PartParams {
                        x: unit.x,
                        y: unit.y,
                        rotation: unit.rotation,
                        ..PartParams::default()
                    })
            } else {
                PartParams {
                    x: unit.x,
                    y: unit.y,
                    rotation: unit.rotation,
                    ..PartParams::default()
                }
            };
            if matches!(
                def.constructor,
                crate::type_::unit_type::UnitEntityKind::TimedKill
            ) {
                params.life = unit.time / unit.lifetime;
            }
            Self::apply_color(unit, def, draw);
            part.draw(&params, regions, draw, time);
        }
        draw.reset();
    }
    pub fn draw_outline(
        unit: &Unit,
        def: &UnitType,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.reset();
        let outline = def
            .outline_region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        if regions.is_found(outline) {
            Self::apply_color(unit, def, draw);
            region(draw, outline, unit.x, unit.y, unit.rotation - 90.0);
            draw.reset();
        }
    }
    pub fn draw_body(
        unit: &Unit,
        def: &UnitType,
        _regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        Self::apply_color(unit, def, draw);
        let body = def
            .region
            .as_ref()
            .expect("UnitType regions loaded before rendering");
        match def.body_draw {
            crate::type_::unit_type::UnitBodyDraw::Default => {
                region(draw, body, unit.x, unit.y, unit.rotation - 90.0);
            }
            crate::type_::unit_type::UnitBodyDraw::SpinSprite => {
                Drawf::spin_sprite(draw, body, unit.x, unit.y, unit.rotation - 90.0);
            }
        }
        draw.reset();
    }
    pub fn cell_color(unit: &Unit, time: f32) -> Color {
        let f = (unit.health / unit.max_health).clamp(0.0, 1.0);
        let mut color = Color::BLACK;
        color.lerp(
            Team::get(unit.team as i32).color,
            f + Mathf::absin(time, (f * 5.0).max(1.0), 1.0 - f),
        );
        color
    }
    pub fn draw_cell(
        unit: &Unit,
        def: &UnitType,
        _regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
    ) {
        Self::apply_color(unit, def, draw);
        draw.color = Self::cell_color(unit, time);
        region(
            draw,
            def.cell_region
                .as_ref()
                .expect("UnitType regions loaded before rendering"),
            unit.x,
            unit.y,
            unit.rotation - 90.0,
        );
        draw.reset();
    }
    pub fn draw_trail(unit: &mut Unit, def: &UnitType, draw: &mut DrawList, time: f32) {
        let scale = if def.use_engine_elevation {
            unit.elevation
        } else {
            1.0
        };
        let color = def.trail_color.unwrap_or(Team::get(unit.team as i32).color);
        let width = (def.engine_size + Mathf::absin(time, 2.0, def.engine_size / 4.0) * scale)
            * def.trail_scl;
        let trail = unit
            .trail
            .get_or_insert_with(|| super::Trail::new(def.trail_length));
        trail.draw(draw, color, width);
    }
    pub fn draw_engines(unit: &Unit, def: &UnitType, draw: &mut DrawList, time: f32) {
        let scale = if def.use_engine_elevation {
            unit.elevation
        } else {
            1.0
        };
        if scale <= 0.0001 {
            return;
        }
        for engine in &def.engines {
            let rot = unit.rotation - 90.0;
            let mut offset = Vec2::new(engine.x, engine.y);
            offset.rotate(rot);
            let radius = (engine.radius + Mathf::absin(time, 2.0, engine.radius / 4.0)) * scale;
            draw.color = engine
                .color
                .or(def.engine_color)
                .unwrap_or(Team::get(unit.team as i32).color);
            draw.push(super::Primitive::Sprite {
                region: "circle".into(),
                center: [unit.x + offset.x, unit.y + offset.y],
                size: [radius * 2.0; 2],
                origin: [radius; 2],
                rotation: 0.0,
            });
            draw.color = def.engine_color_inner;
            draw.push(super::Primitive::Sprite {
                region: "circle".into(),
                center: [
                    unit.x + offset.x - Angles::trnsx(rot + engine.rotation, radius / 4.0),
                    unit.y + offset.y - Angles::trnsy(rot + engine.rotation, radius / 4.0),
                ],
                size: [radius; 2],
                origin: [radius / 2.0; 2],
                rotation: 0.0,
            });
        }
        draw.color = Color::WHITE;
    }
    pub fn draw_weapon_outline(
        unit: &Unit,
        weapon: &Weapon,
        mount: &WeaponMount,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let name = format!("{}-outline", weapon.name);
        if !regions.has_region(&name) {
            return;
        }
        let [x, y, rotation] = weapon_transform(unit, weapon, mount);
        draw.scale[0] = if weapon.flip_sprite { -1.0 } else { 1.0 };
        sprite(draw, regions, &name, x, y, rotation);
        draw.scale[0] = 1.0;
    }
    pub fn draw_weapon(
        unit: &Unit,
        def: &UnitType,
        weapon: &Weapon,
        mount: &WeaponMount,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        time: f32,
    ) {
        let z = draw.z;
        draw.z += weapon.layer_offset;
        let [x, y, rotation] = weapon_transform(unit, weapon, mount);
        if weapon.shadow > 0.0 {
            Drawf::shadow(draw, x, y, weapon.shadow, 1.0);
        }
        if weapon.top {
            Self::draw_weapon_outline(unit, weapon, mount, regions, draw);
        }
        let mut params = part_params(unit, weapon, mount, x, y, rotation + 90.0);
        params.side_multiplier = if weapon.flip_sprite { -1 } else { 1 };
        for part_ref in &weapon.parts {
            let part = part_ref.borrow();
            if part.under {
                params.recoil = if part.recoil_index >= 0 {
                    mount
                        .recoils
                        .as_ref()
                        .map_or(mount.recoil, |recoils| recoils[part.recoil_index as usize])
                } else {
                    mount.recoil
                };
                Self::apply_color(unit, def, draw);
                part.draw(&params, regions, draw, time);
            }
        }
        let previous = draw.scale[0];
        draw.scale[0] *= if weapon.flip_sprite { -1.0 } else { 1.0 };
        Self::apply_color(unit, def, draw);
        if regions.has_region(&weapon.name) {
            sprite(draw, regions, &weapon.name, x, y, rotation);
        }
        let cell = format!("{}-cell", weapon.name);
        if regions.has_region(&cell) {
            draw.color = Self::cell_color(unit, time);
            sprite(draw, regions, &cell, x, y, rotation);
            draw.color = Color::WHITE;
        }
        let heat = format!("{}-heat", weapon.name);
        if regions.has_region(&heat) && mount.heat > 0.0 {
            draw.color = Color {
                a: mount.heat,
                ..weapon.heat_color.get()
            };
            draw.blend = BlendMode::Additive;
            sprite(draw, regions, &heat, x, y, rotation);
            draw.blend = BlendMode::Normal;
            draw.color = Color::WHITE;
        }
        draw.scale[0] = previous;
        for part_ref in &weapon.parts {
            let part = part_ref.borrow();
            if !part.under {
                params.recoil = if part.recoil_index >= 0 {
                    mount
                        .recoils
                        .as_ref()
                        .map_or(mount.recoil, |recoils| recoils[part.recoil_index as usize])
                } else {
                    mount.recoil
                };
                Self::apply_color(unit, def, draw);
                part.draw(&params, regions, draw, time);
            }
        }
        draw.scale[0] = 1.0;
        draw.z = z;
    }
    /// UnitType.drawItems uses the canonical stack and ItemsComp.itemTime.
    pub fn draw_items(
        unit: &Unit,
        def: &UnitType,
        world: &World,
        draw: &mut DrawList,
        time: f32,
        pixelate: bool,
        _ui_scale: f32,
    ) {
        Self::apply_color(unit, def, draw);
        if unit.item_time > 0.01 {
            let stack = unit.stack.borrow();
            let Some(item_ref) = &stack.item else { return };
            let sin = Mathf::absin(time, 5.0, 1.0);
            let size = (5.0 + sin) * unit.item_time;
            let x = unit.x + Angles::trnsx(unit.rotation + 180.0, def.item_offset_y);
            let y = unit.y + Angles::trnsy(unit.rotation + 180.0, def.item_offset_y);
            draw.mix = Color {
                a: sin * 0.1,
                ..Pal::ACCENT
            };
            let item = world.items.resolve(item_ref);
            let icon = item
                .full_icon
                .as_ref()
                .expect("Item icons loaded before rendering");
            draw.sprite(&icon.name, x, y, size, size, unit.rotation);
            draw.mix = Color::CLEAR;
            let size = ((3.0 + sin) * unit.item_time + 0.5) * 2.0;
            draw.color = Pal::ACCENT;
            let ring = def
                .item_circle_region
                .as_ref()
                .expect("UnitType regions loaded before rendering");
            draw.sprite(&ring.name, x, y, size, size, 0.0);
            // A control switch replaces the old controller before the next
            // UnitWorld update refreshes its cached local flag (notably while paused).
            if unit.local && unit.is_player() && !pixelate {
                let integer_positions = draw.text_integer_positions;
                draw.text_integer_positions = false;
                draw.text(
                    stack.amount.to_string(),
                    [x, y - 3.0],
                    0.25 * unit.item_time,
                    0.0,
                    super::draw::align::CENTER | super::draw::align::TOP,
                    super::draw::FontKind::Outline,
                );
                draw.text_integer_positions = integer_positions;
            }
            draw.reset();
        }
    }
    pub fn draw_abilities(
        unit: &mut Unit,
        def: &UnitType,
        draw: &mut DrawList,
        animate_shields: bool,
        time: f32,
        regions: &impl RegionSource,
    ) {
        if !unit.added {
            return;
        }
        // The source foreach retains its original ability array while each
        // entry remains the same mutable Ability object visible to callbacks.
        let abilities = unit.abilities.clone();
        for ability in &abilities {
            draw.reset();
            match &**ability {
                crate::entities::abilities::Ability::ArmorPlate(plate) => plate.draw(
                    unit,
                    draw,
                    &mut UnitRenderer,
                    regions,
                    &def.name,
                    def.region
                        .as_ref()
                        .expect("UnitType regions loaded before rendering"),
                    Team::get(unit.team as i32).color,
                    time,
                ),
                other => other.draw(
                    unit,
                    draw,
                    animate_shields,
                    time,
                    regions,
                    def.shield_color
                        .unwrap_or(Team::get(unit.team as i32).color),
                ),
            }
        }
        draw.reset();
    }
    pub(super) fn apply_chassis_color(
        unit: &Unit,
        def: &UnitType,
        world: &World,
        draw: &mut DrawList,
    ) {
        Self::apply_color(unit, def, draw);
        if unit.drown_time > 0.0 {
            if let Some(floor) = &unit.last_drown_floor {
                let mut color = world.resolve_block(floor).map_color;
                color.mul(0.83);
                draw.mix = mix_color(color, unit.drown_time * 0.9);
            }
        }
    }
    pub fn apply_color(unit: &Unit, def: &UnitType, draw: &mut DrawList) {
        draw.color = Color::WHITE;
        let mut mix = Color::WHITE;
        if def.heal_flash {
            mix.lerp(
                def.heal_color,
                (unit.heal_time - unit.hit_time).clamp(0.0, 1.0),
            );
        }
        let heal = if def.heal_flash { Mathf::clamp(unit.heal_time) } else { 0.0 };
        draw.mix = mix_color(mix, unit.hit_time.max(heal));
    }
}
// Arc Draw.mixcol clamps the amount before packing the batch mix color.
fn mix_color(mut color: Color, amount: f32) -> Color {
    color.a = Mathf::clamp(amount);
    super::drawf::packed_vertex_color(color.to_float_bits())
}
fn part_params(
    _unit: &Unit,
    weapon: &Weapon,
    mount: &WeaponMount,
    x: f32,
    y: f32,
    rotation: f32,
) -> PartParams {
    PartParams {
        warmup: mount.warmup,
        reload: mount.reload / weapon.reload,
        smooth_reload: mount.smooth_reload,
        heat: mount.heat,
        recoil: mount.recoil,
        charge: mount.charge,
        x,
        y,
        rotation,
        ..PartParams::default()
    }
}
fn weapon_transform(unit: &Unit, weapon: &Weapon, mount: &WeaponMount) -> [f32; 3] {
    let rotation = unit.rotation - 90.0;
    let recoil = (mount.recoil as f64).powf(weapon.recoil_pow as f64) as f32 * weapon.recoil;
    let wr = rotation
        + if weapon.rotate {
            mount.rotation
        } else {
            weapon.base_rotation
        };
    [
        unit.x
            + Angles::trnsx_xy(rotation, weapon.x, weapon.y)
            + Angles::trnsx_xy(wr, 0.0, -recoil),
        unit.y
            + Angles::trnsy_xy(rotation, weapon.x, weapon.y)
            + Angles::trnsy_xy(wr, 0.0, -recoil),
        wr,
    ]
}
fn sprite(
    draw: &mut DrawList,
    regions: &impl RegionSource,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
) {
    let region = regions.region(name);
    draw.sprite(
        name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}

fn region(draw: &mut DrawList, region: &TextureRegion, x: f32, y: f32, rotation: f32) {
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}

impl crate::entities::abilities::ArmorPlateDraw for UnitRenderer {
    fn armor_shine(
        &mut self,
        draw: &mut DrawList,
        region: &TextureRegion,
        x: f32,
        y: f32,
        rotation: f32,
        progress: f32,
        time: f32,
        color: Color,
    ) {
        Drawf::unit_armor(draw, region, x, y, rotation, progress, time, color);
    }
}
