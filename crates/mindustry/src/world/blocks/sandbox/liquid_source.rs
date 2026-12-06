// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        Block, Building, BuildingRef,
        meta::{BlockGroup, env},
    },
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug, Default)]
pub struct LiquidSource;
impl LiquidSource {
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.has_liquids = true;
        block.liquid_capacity = 10000.;
        block.configurable = true;
        block.outputs_liquid = true;
        block.save_config = true;
        block.no_update_disabled = true;
        block.display_flow = false;
        block.group = BlockGroup::Liquids;
        block.env_enabled = env::ANY;
        block.clear_on_double_tap = true;
    }
    pub fn update(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        source: Option<crate::ctype::ContentRef>,
        mut unit: Option<&mut Unit>,
        mut building: Option<&mut Building>,
    ) -> io::Result<()> {
        use crate::world::blocks::defense::block_unit_world::{
            resolve_building, resolve_building_mut,
        };
        let block = resolve_building(
            world,
            access,
            receiver,
            unit.as_deref(),
            building.as_deref(),
        )
        .block.clone();
        let capacity = world.resolve_block(&block).liquid_capacity;
        let liquids = resolve_building_mut(
            world,
            access,
            receiver,
            unit.as_deref_mut(),
            building.as_deref_mut(),
        )
        .liquids
        .as_mut()
        .unwrap();
        if let Some(source) = source {
            liquids.set(&source, capacity);
            crate::world::blocks::liquid::transfer_refs::dump_liquid_ref(
                world, combat, access, frame, receiver, &source, 2., -1, unit, building,
            )?;
        } else {
            liquids.clear();
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default)]
pub struct LiquidSourceBuild {
    pub source: Option<crate::ctype::ContentRef>,
}
impl LiquidSourceBuild {
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&(self.source.as_ref().map_or(-1, |liquid| liquid.id()) as i16).to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8, map: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
        let id = if revision == 1 {
            let mut b = [0; 2];
            input.read_exact(&mut b)?;
            i16::from_be_bytes(b)
        } else {
            let mut b = [0];
            input.read_exact(&mut b)?;
            b[0] as i8 as i16
        };
        self.source = if id == -1 { None } else { map(id) };
        Ok(())
    }
}
