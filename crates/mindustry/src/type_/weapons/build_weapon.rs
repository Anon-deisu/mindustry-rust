// Source: core/src/mindustry/type/weapons/BuildWeapon.java
//! A visual-only builder turret. Its bullet definition is a separately registered
//! default BulletType, matching the Java initializer; it never fires a projectile.
use crate::{
    arc::math::Angles,
    core::World,
    entities::{comp::unit_comp::Unit, units::weapon_mount::WeaponMount},
    game::Rules,
    graphics::draw::DrawList,
    type_::{UnitType, Weapon},
};

#[derive(Clone, Debug, Default)]
pub struct BuildWeapon;

impl BuildWeapon {
    pub fn configure_base(&self, base: &mut Weapon) {
        base.rotate = true;
        base.no_attack = true;
        base.predict_target = false;
        base.display = false;
        base.use_attack_range = false;
    }

    /// Runs before Weapon.update, using the canonical front BuildPlan rather than
    /// an independent cursor target or duplicate construction queue.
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
        if unit.actively_building(definition, world, rules, editor) {
            let plan = unit.build_plan().unwrap();
            mount.aim_x = plan.draw_x(world);
            mount.aim_y = plan.draw_y(world);
        } else {
            let rotation = unit.rotation - 90.0;
            let weapon_rotation = rotation + base.base_rotation;
            mount.aim_x = unit.x
                + Angles::trnsx_xy(rotation, base.x, base.y)
                + Angles::trnsx_xy(weapon_rotation, base.shoot_x, base.shoot_y);
            mount.aim_y = unit.y
                + Angles::trnsy_xy(rotation, base.x, base.y)
                + Angles::trnsy_xy(weapon_rotation, base.shoot_x, base.shoot_y);
        }
    }

    /// Called after the base weapon sprite/parts, as in BuildWeapon.draw.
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
        animate_shields: bool,
        draw: &mut DrawList,
    ) {
        if !unit.actively_building(definition, world, rules, editor) {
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
        let px = wx + Angles::trnsx_xy(weapon_rotation, base.shoot_x, base.shoot_y);
        let py = wy + Angles::trnsy_xy(weapon_rotation, base.shoot_x, base.shoot_y);
        unit.draw_building_beam(
            px,
            py,
            definition,
            world,
            rules,
            editor,
            time,
            animate_shields,
            draw,
        );
        draw.z = z;
    }
}
