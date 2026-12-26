// Source: core/src/mindustry/type/weapons/MineWeapon.java
// Source: core/src/mindustry/type/UnitType.java
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    entities::{comp::unit_comp::Unit, units::weapon_mount::WeaponMount},
    game::Rules,
    graphics::{
        Drawf, Layer, Lod, Pal,
        draw::{DrawList, Primitive, RegionSource},
    },
    type_::{UnitType, Weapon},
};

#[derive(Clone, Debug, Default)]
pub struct MineWeapon;
impl MineWeapon {
    pub fn configure_base(&self, base: &mut Weapon) {
        base.rotate = true;
        base.no_attack = true;
        base.predict_target = false;
        base.display = false;
        base.use_attack_range = false;
    }
    pub fn before_update(
        &self,
        base: &Weapon,
        unit: &Unit,
        mount: &mut WeaponMount,
        world: &World,
        definition: &UnitType,
        rules: &Rules,
        editor: bool,
    ) {
        mount.shoot = false;
        mount.rotate = true;
        if self.mining(unit, definition, world, rules, editor) {
            let tile = world.tile_at(unit.mine_tile.unwrap()).unwrap();
            let block = world.block(tile.block);
            mount.aim_x = tile.drawx(block);
            mount.aim_y = tile.drawy(block);
        } else {
            let weapon_rotation = unit.rotation - 90.0 + base.base_rotation;
            mount.aim_x = unit.x
                + Angles::trnsx_xy(unit.rotation - 90.0, base.x, base.y)
                + Angles::trnsx_xy(weapon_rotation, base.shoot_x, base.shoot_y);
            mount.aim_y = unit.y
                + Angles::trnsy_xy(unit.rotation - 90.0, base.x, base.y)
                + Angles::trnsy_xy(weapon_rotation, base.shoot_x, base.shoot_y);
        }
    }
    pub fn mining(
        &self,
        unit: &Unit,
        definition: &UnitType,
        world: &World,
        rules: &Rules,
        editor: bool,
    ) -> bool {
        unit.mine_tile.is_some() && !unit.actively_building(definition, world, rules, editor)
    }
    /// Called after the ordinary Weapon draw, preserving the original saved Z value.
    pub fn draw(
        &self,
        base: &Weapon,
        unit: &Unit,
        mount: &WeaponMount,
        definition: &UnitType,
        world: &World,
        rules: &Rules,
        editor: bool,
        time: f32,
        opacity: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lod: &Lod,
    ) {
        if !self.mining(unit, definition, world, rules, editor) {
            return;
        }
        let z = draw.z;
        let rotation = unit.rotation - 90.0;
        let weapon_rotation = rotation + if base.rotate { mount.rotation } else { 0.0 };
        let wx = unit.x
            + Angles::trnsx_xy(rotation, base.x, base.y)
            + Angles::trnsx_xy(weapon_rotation, 0.0, -mount.recoil);
        let wy = unit.y
            + Angles::trnsy_xy(rotation, base.x, base.y)
            + Angles::trnsy_xy(weapon_rotation, 0.0, -mount.recoil);
        let shoot_y = base.shoot_y + Mathf::absin(time, 1.1, 0.5);
        let px = wx + Angles::trnsx_xy(weapon_rotation, base.shoot_x, shoot_y);
        let py = wy + Angles::trnsy_xy(weapon_rotation, base.shoot_x, shoot_y);
        let tile = world.tile_at(unit.mine_tile.unwrap()).unwrap();
        let x = tile.x as f32 * 8.0;
        let y = tile.y as f32 * 8.0;
        let end = Vec2::new(
            x + Mathf::sin_scaled(time + 48.0, 12.0, 1.0),
            y + Mathf::sin_scaled(time + 48.0, 14.0, 1.0),
        );
        draw.z = Layer::FLYING_UNIT + 0.1;
        let factor = 0.7 + Mathf::absin(time, 0.5, 0.3);
        let mut color = Color::LIGHT_GRAY;
        color.lerp(Color::WHITE, factor);
        color.a = opacity;
        draw.color = color;
        Drawf::laser_edge(
            draw,
            &regions.region("minelaser"),
            &regions.region("minelaser-end"),
            px,
            py,
            end.x,
            end.y,
            0.75,
            lod,
        );
        if unit.local {
            draw.color = Pal::ACCENT;
            let radius = 4.0 * Mathf::sqrt(2.0);
            let points = (0..4)
                .map(|i| {
                    let angle = time + i as f32 * 90.0;
                    [
                        x + Angles::trnsx(angle, radius),
                        y + Angles::trnsy(angle, radius),
                    ]
                })
                .collect();
            draw.push(Primitive::Polyline {
                points,
                stroke: 1.0,
                closed: true,
            });
        }
        draw.color = Color::WHITE;
        draw.z = z;
    }
}
