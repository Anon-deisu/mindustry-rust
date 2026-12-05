// Source: core/src/mindustry/world/blocks/environment/CharacterOverlay.java
// Source: core/src/mindustry/world/blocks/environment/RuneOverlay.java
// Source: core/src/mindustry/world/blocks/environment/ColoredFloor.java
// Source: core/src/mindustry/world/blocks/environment/ColoredWall.java
use super::{EnvironmentBlock, EnvironmentRuntime};
use crate::{
    TeamId,
    arc::graphics::Color,
    core::World,
    entities::units::BuildPlan,
    graphics::draw::{DrawList, RegionSource},
    io::type_io::Object,
};
impl EnvironmentRuntime {
    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: &[BuildPlan],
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
                    let alpha = draw.color.a;
                    draw.color = Color::rgba8888((color | 0xff) as u32);
                    draw.color.a = alpha;
                }
                default(draw);
            }
            EnvironmentBlock::SteamVent(_) => return false,
            _ => return false,
        }
        true
    }
}
