// Source: core/src/mindustry/world/blocks/environment/CharacterOverlay.java
// Source: core/src/mindustry/world/blocks/environment/RuneOverlay.java
// Source: core/src/mindustry/world/blocks/environment/ColoredFloor.java
// Source: core/src/mindustry/world/blocks/environment/ColoredWall.java
// Source: core/src/mindustry/world/blocks/environment/RemoveOre.java
// Source: core/src/mindustry/world/blocks/environment/RemoveWall.java
use super::{EnvironmentBlock, EnvironmentRuntime};
use crate::{
    TeamId,
    arc::graphics::Color,
    core::World,
    entities::units::BuildPlan,
    graphics::draw::{DrawList, RegionSource},
    io::type_io::Object,
};

/// Draw.tint changes RGB without replacing the plan's placement opacity.
pub(super) fn tint(draw: &mut DrawList, color: Color) {
    draw.color = Color {
        a: draw.color.a,
        ..color
    };
}

impl EnvironmentRuntime {
    pub fn picked_rotation(
        &self,
        tile: &crate::world::Tile,
        block: &crate::ctype::ContentRef,
    ) -> Option<i32> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::CharacterOverlay(_) => {
                Some(super::CharacterOverlay::rotation(tile.overlay_data) as i32)
            }
            EnvironmentBlock::RuneOverlay(overlay) => Some(overlay.picked_rotation(tile)),
            _ => None,
        }
    }

    /// Removal tools replace the pulsing placement mix with opacity alone.
    pub(crate) fn removal_plan_alpha(
        &self,
        plan: &BuildPlan,
        valid: bool,
        alpha: f32,
    ) -> Option<f32> {
        let definition = self.definitions.get(&plan.block.as_ref()?.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::RemoveOre(_) | EnvironmentBlock::RemoveWall(_) => {
                Some(if valid { alpha } else { alpha * 0.2 })
            }
            _ => None,
        }
    }

    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: crate::input::input_handler::QueryEachable<'_>,
        _plan_team: Option<TeamId>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        default: &mut impl FnMut(&mut DrawList),
    ) -> bool {
        let Some(reference) = &plan.block else {
            return false;
        };
        let Some(definition) = self.definitions.get(&reference.object_id()) else {
            return false;
        };
        let block = world.resolve_block(reference);
        let definition = definition.borrow();
        let config = match plan.config.as_deref() {
            Some(Object::Integer(value)) => Some(*value),
            _ => None,
        };
        match &*definition {
            EnvironmentBlock::CharacterOverlay(configure) => configure.draw_plan(
                plan.draw_x(world),
                plan.draw_y(world),
                plan.rotation,
                config,
                regions,
                draw,
            ),
            EnvironmentBlock::RuneOverlay(configure) => configure.draw_plan(
                block,
                plan.draw_x(world),
                plan.draw_y(world),
                config,
                regions,
                draw,
            ),
            EnvironmentBlock::ColoredFloor(_) | EnvironmentBlock::ColoredWall(_) => {
                if let Some(color) = config {
                    tint(draw, Color::rgba8888((color | 0xff) as u32));
                }
                default(draw);
            }
            EnvironmentBlock::SteamVent(_) => return false,
            _ => return false,
        }
        true
    }
}
