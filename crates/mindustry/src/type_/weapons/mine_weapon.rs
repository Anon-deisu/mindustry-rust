// Source: core/src/mindustry/type/weapons/MineWeapon.java
// Source: core/src/mindustry/type/UnitType.java
use crate::{
    arc::math::{Angles, Mathf},
    core::World,
    entities::{comp::unit_comp::Unit, units::weapon_mount::WeaponMount},
    game::Rules,
    graphics::{
        Lod, UnitRenderer,
        draw::{DrawList, RegionSource},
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
            let block = world.resolve_block(&tile.block);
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
        unit.mining(definition, world, rules, editor)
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
        UnitRenderer::draw_mining_beam(
            unit, definition, world, rules, editor, time, opacity, regions, draw, lod, px, py,
        );
        draw.z = z;
    }
}
