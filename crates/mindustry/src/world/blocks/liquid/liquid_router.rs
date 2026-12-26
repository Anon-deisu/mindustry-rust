// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
use super::LiquidWorldView;

#[derive(Debug, Clone, Copy, Default)]
pub struct LiquidRouter {
    pub liquid_padding: f32,
}
use crate::ContentId;

#[derive(Debug, Clone, Copy, Default)]
pub struct LiquidRouterBuild;
impl LiquidRouterBuild {
    pub fn accept_liquid<K: Copy + Eq>(
        world: &impl LiquidWorldView<K>,
        position: K,
        liquid: ContentId,
    ) -> bool {
        let liquids = world.building(position).liquids.as_ref().unwrap();
        liquids.current() == liquid || liquids.current_amount() < 0.2
    }
    pub fn update_ref(
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        receiver: &crate::world::BuildingRef,
    ) -> std::io::Result<()> {
        let current = crate::world::blocks::defense::block_unit_world::resolve_building(
            world, access, receiver, None, None,
        )
        .liquids
        .as_ref()
        .unwrap()
        .current();
        super::transfer_refs::dump_liquid_ref(
            world, combat, access, frame, receiver, current, 2.0, -1, None, None,
        )
    }
}
