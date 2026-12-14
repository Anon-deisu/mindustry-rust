// Source: core/src/mindustry/world/blocks/RotBlock.java

/// A building whose build animation can rotate independently of its tile.
pub trait RotBlock {
    fn build_rotation(&self) -> f32;
}

impl RotBlock for crate::world::blocks::distribution::MassDriverBuild {
    fn build_rotation(&self) -> f32 {
        self.rotation
    }
}

impl RotBlock for crate::world::blocks::defense::turrets::BaseTurretBuild {
    fn build_rotation(&self) -> f32 {
        self.rotation
    }
}

impl RotBlock for crate::world::blocks::units::repair_turret::RepairPointBuild {
    fn build_rotation(&self) -> f32 {
        self.rotation
    }
}
