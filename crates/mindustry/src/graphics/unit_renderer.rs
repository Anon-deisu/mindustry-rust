// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/type/Weapon.java
//! Shared body, cell, engine, mount and shadow drawing for the canonical Unit.
//! Ground chassis, legs, payload contents, parts, shields and beams are separate
//! source branches and are not replaced by a body-only implementation here.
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
    type_::{UnitType, Weapon},
};

pub struct UnitRenderer;
impl UnitRenderer {
    /// Renderer-only target projections from the canonical live store. Capture
    /// once before mutably drawing mounts so RepairBeam retains its state.
    pub fn repair_targets(
        units: &std::collections::BTreeMap<crate::EntityId, Unit>,
    ) -> std::collections::BTreeMap<
        crate::EntityId,
        crate::type_::weapons::repair_beam_weapon::HealBeamTarget,
    > {
        units
            .iter()
            .map(|(&id, unit)| {
                (
                    id,
                    crate::type_::weapons::repair_beam_weapon::HealBeamTarget {
                        id,
                        x: unit.x,
                        y: unit.y,
                        hit_size: unit.hit_size,
                        rotation: unit.rotation,
                    },
                )
            })
            .collect()
    }
    /// Original weapon subclass draw overrides after their base sprite/parts.
    /// The temporary ownership move is restored; healing lastEnd/offset remains
    /// in the one canonical mount, never in a detached clone.
    pub fn draw_weapon_behaviors(
        unit: &mut Unit,
        def: &UnitType,
        world: &World,
        unit_targets: &std::collections::BTreeMap<
            crate::EntityId,
            crate::type_::weapons::repair_beam_weapon::HealBeamTarget,
        >,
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
            entities::units::weapon_mount::WeaponTargetId,
            type_::{weapon::WeaponBehavior, weapons::repair_beam_weapon::HealBeamTarget},
        };
        if unit.hidden_in_fog {
            return;
        }
        let mut mounts = std::mem::take(&mut unit.mounts);
        for mount in &mut mounts {
            let weapon = &def.weapons[mount.weapon_index];
            match &weapon.behavior {
                WeaponBehavior::Base | WeaponBehavior::PointDefense(_) => {}
                WeaponBehavior::RepairBeam(repair) => {
                    let target = mount.target.and_then(|target| match target {
                        WeaponTargetId::Unit(id) => unit_targets.get(&id).copied(),
                        WeaponTargetId::Building(id) => {
                            world.buildings.get(&id).map(|building| HealBeamTarget {
                                id,
                                x: building.x,
                                y: building.y,
                                hit_size: world.block(building.block).size as f32 * 8.0,
                                rotation: 0.0,
                            })
                        }
                        WeaponTargetId::Bullet(_) | WeaponTargetId::Position { .. } => None,
                    });
                    repair.draw(weapon, unit, mount, target, time, regions, draw, lod);
                }
                WeaponBehavior::Mine(mine) => mine.draw(
                    weapon,
                    unit,
                    mount,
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
                    weapon,
                    unit,
                    mount,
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
        unit.mounts = mounts;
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
        let floor = world.tile_world(x, y).map_or(0, |tile| tile.floor);
        let dest = if world.floors[&floor].can_shadow {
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
        draw.sprite(name, unit.x, unit.y, size, size, unit.rotation - 90.0);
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
        let z = if !unit.added {
            draw.z
        } else if unit.elevation > 0.5 || (def.flying && unit.dead) {
            def.flying_layer
        } else {
            def.ground_layer + (def.hit_size / 4000.0).clamp(0.0, 0.01)
        };
        draw.z = (z - 0.01).min(Layer::BULLET - 1.0);
        if def.draw_soft_shadow {
            Self::draw_soft_shadow(unit, def, regions, draw, linear, 1.0);
        }
        draw.z = z;
        if def.draw_body {
            Self::draw_outline(unit, def, regions, draw);
        }
        for mount in &unit.mounts {
            let weapon = &def.weapons[mount.weapon_index];
            if !weapon.top {
                draw.z = z + weapon.layer_offset;
                Self::draw_weapon_outline(unit, weapon, mount, regions, draw);
                draw.z = z;
            }
        }
        if def.engine_layer > 0.0 {
            draw.z = def.engine_layer;
        }
        Self::draw_engines(unit, def, draw, time);
        draw.z = z;
        if def.draw_body {
            Self::draw_body(unit, def, regions, draw);
        }
        if def.draw_cell {
            Self::draw_cell(unit, def, regions, draw, time);
        }
        for mount in &unit.mounts {
            Self::draw_weapon(
                unit,
                def,
                &def.weapons[mount.weapon_index],
                mount,
                regions,
                draw,
                time,
            );
        }
        for part in &def.parts {
            let mut params = if part.weapon_index >= 0 {
                unit.mounts
                    .get(part.weapon_index as usize)
                    .map(|mount| {
                        part_params(
                            unit,
                            &def.weapons[mount.weapon_index],
                            mount,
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
        let name = format!("{}-outline", def.name);
        if regions.has_region(&name) {
            Self::apply_color(unit, def, draw);
            region(
                draw,
                def.outline_region
                    .as_ref()
                    .expect("UnitType regions loaded before rendering"),
                unit.x,
                unit.y,
                unit.rotation - 90.0,
            );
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
        region(
            draw,
            def.region
                .as_ref()
                .expect("UnitType regions loaded before rendering"),
            unit.x,
            unit.y,
            unit.rotation - 90.0,
        );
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
            draw.sprite(
                "circle",
                unit.x + offset.x,
                unit.y + offset.y,
                radius * 2.0,
                radius * 2.0,
                0.0,
            );
            draw.color = def.engine_color_inner;
            draw.sprite(
                "circle",
                unit.x + offset.x - Angles::trnsx(rot + engine.rotation, radius / 4.0),
                unit.y + offset.y - Angles::trnsy(rot + engine.rotation, radius / 4.0),
                radius,
                radius,
                0.0,
            );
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
        for part in &weapon.parts {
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
                ..weapon.heat_color
            };
            draw.blend = BlendMode::Additive;
            sprite(draw, regions, &heat, x, y, rotation);
            draw.blend = BlendMode::Normal;
            draw.color = Color::WHITE;
        }
        draw.scale[0] = previous;
        for part in &weapon.parts {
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
    pub fn draw_abilities(unit: &Unit, draw: &mut DrawList, animate_shields: bool) {
        if !unit.added {
            return;
        }
        for ability in &unit.abilities {
            draw.reset();
            ability.draw(unit, draw, animate_shields);
        }
        draw.reset();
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
        mix.a = unit.hit_time.max(if def.heal_flash {
            unit.heal_time.clamp(0.0, 1.0)
        } else {
            0.0
        });
        draw.mix = mix;
    }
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
