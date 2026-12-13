// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
use super::runtime::LogisticsState;
use std::io::{self, Read, Write};
impl LogisticsState {

    pub fn remap_item_ids(
        &mut self,
        mut map: impl FnMut(crate::ContentId) -> Option<crate::ContentId>,
    ) {
        match self {
            Self::BufferedItemBridge(s) => s.buffer.remap_items(map),
            Self::Junction(s) => s.buffer.remap_items(map),
            _ => {}
        }
    }
    pub fn revision(&self) -> u8 {
        match self {
            Self::LiquidSource(_)
            | Self::Conveyor(_)
            | Self::LaunchPad(_)
            | Self::LandingPad(_)
            | Self::Accelerator(_)
            | Self::Duct(_)
            | Self::DuctRouter(_)
            | Self::StackRouter(_)
            | Self::Junction(_)
            | Self::ItemBridge(_)
            | Self::BufferedItemBridge(_)
            | Self::LiquidBridge(_)
            | Self::Core(_)
            | Self::PowerGenerator(_)
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::HeaterGenerator(_)
            | Self::NuclearReactor(_)
            | Self::ImpactReactor(_)
            | Self::VariableReactor(_)
            | Self::Unloader(_) => 1,
            Self::Sorter(_) => 2,
            Self::OverflowGate => 4,
            _ => 0,
        }
    }
    pub fn write_saved(&self, output: &mut impl Write) -> io::Result<u8> {
        match self {
            Self::LiquidSource(state) => state.write(output)?,
            Self::ItemSource(state) => state.write(output)?,
            Self::ItemVoid(_) => {},
            Self::StackConveyor(state) => state.write(output)?,
            Self::MassDriver(state) => state.write(output)?,
            Self::LaunchPad(state) => state.write(output)?,
            Self::LandingPad(state) => state.write(output)?,
            Self::Accelerator(state) => state.write(output)?,
            Self::Conveyor(s) => s.write(output)?,
            Self::Duct(s) => s.write(output)?,
            Self::DuctRouter(s) => s.write(output)?,
            Self::StackRouter(s) => s.router.write(output)?,
            Self::DuctJunction(s) => s.write(output)?,
            Self::Junction(s) => s.write(output)?,
            Self::Sorter(s) => s.write(output)?,
            Self::ItemBridge(s) | Self::LiquidBridge(s) => s.write(output)?,
            Self::BufferedItemBridge(s) => s.write(output)?,
            Self::Core(s) => s.write(output)?,
            Self::PowerGenerator(s) | Self::SolarGenerator(s) => s.write(output)?,
            Self::ThermalGenerator(s) => s.generator.write(output)?,
            Self::ConsumeGenerator(s) => s.generator.write(output)?,
            Self::HeaterGenerator(s) => s.write(output)?,
            Self::NuclearReactor(s) => s.write(output)?,
            Self::ImpactReactor(s) => s.write(output)?,
            Self::VariableReactor(s) => s.write(output)?,
            Self::Unloader(s) => s.write(output)?,
            Self::DirectionalUnloader(s) => s.write(output)?,
            Self::Router(_)
            | Self::OverflowGate
            | Self::OverflowDuct(_)
            | Self::Conduit(_)
            | Self::LiquidVoid
            | Self::LiquidRouter
            | Self::LiquidBlock
            | Self::LiquidJunction
            | Self::Storage { .. }
            | Self::PowerNode
            | Self::LongPowerNode(_)
            | Self::PowerVoid
            // BeamNodeBuild has no write override: its four links/dests and
            // lastChange are recomputed after load, not additional wire fields.
            | Self::BeamNode(_)
            | Self::PowerDiode
            | Self::Battery
            | Self::DuctBridge(_)
            | Self::DirectionBridge(_)
            | Self::DirectionLiquidBridge(_) => {}
        }
        Ok(self.revision())
    }
    pub fn read_saved(&mut self, input: &mut impl Read, revision: u8,
        map_item: &mut dyn FnMut(crate::ContentId) -> Option<crate::ctype::ContentRef>,
        map_liquid: &mut dyn FnMut(crate::ContentId) -> Option<crate::ctype::ContentRef>,
    ) -> io::Result<()> {
        match self {
            Self::LiquidSource(state) => state.read(input,revision,map_liquid)?,
            Self::ItemSource(state) => state.read(input,map_item)?,
            Self::ItemVoid(_) => {},
            Self::StackConveyor(state) => state.read(input)?,
            Self::MassDriver(state) => state.read(input)?,
            Self::LaunchPad(state) => state.read(input, revision)?,
            Self::LandingPad(state) => state.read(input, revision, map_item)?,
            Self::Accelerator(state) => state.read(input, revision)?,
            Self::Conveyor(s) => s.read(input, revision,map_item)?,
            Self::Duct(s) => s.read(input, revision, None)?,
            Self::DuctRouter(s) => s.read(input, revision,map_item)?,
            Self::StackRouter(s) => s.router.read(input, revision,map_item)?,
            Self::DuctJunction(s) => s.read(input,map_item)?,
            Self::Junction(s) => s.read(input, revision)?,
            Self::Sorter(s) => {
                s.read_current(input,map_item)?;
                if revision == 1 {
                    crate::world::directional_item_buffer::DirectionalItemBuffer::new(20)
                        .read(input, false)?;
                }
            }
            Self::OverflowGate => {
                if revision == 1 {
                    crate::world::directional_item_buffer::DirectionalItemBuffer::new(25)
                        .read(input, false)?;
                } else if revision == 3 {
                    let mut bytes = [0; 4];
                    input.read_exact(&mut bytes)?;
                }
            }
            Self::ItemBridge(s) | Self::LiquidBridge(s) => s.read(input, revision)?,
            Self::BufferedItemBridge(s) => s.read(input, revision)?,
            Self::Core(s) => s.read(input, revision)?,
            Self::PowerGenerator(s) | Self::SolarGenerator(s) => s.read(input, revision)?,
            Self::ThermalGenerator(s) => s.generator.read(input, revision)?,
            Self::ConsumeGenerator(s) => s.generator.read(input, revision)?,
            Self::HeaterGenerator(s) => s.read(input, revision)?,
            Self::NuclearReactor(s) => s.read(input, revision)?,
            Self::ImpactReactor(s) => s.read(input, revision)?,
            Self::VariableReactor(s) => s.read(input, revision)?,
            Self::Unloader(s) => s.read(input, revision,map_item)?,
            Self::DirectionalUnloader(s) => s.read(input,map_item)?,
            Self::Router(_)
            | Self::OverflowDuct(_)
            | Self::Conduit(_)
            | Self::LiquidVoid
            | Self::LiquidRouter
            | Self::LiquidBlock
            | Self::LiquidJunction
            | Self::Storage { .. }
            | Self::PowerNode
            | Self::LongPowerNode(_)
            | Self::PowerVoid
            | Self::BeamNode(_)
            | Self::PowerDiode
            | Self::Battery
            | Self::DuctBridge(_)
            | Self::DirectionBridge(_)
            | Self::DirectionLiquidBridge(_) => {}
        }
        Ok(())
    }
    pub fn after_saved_read(&mut self, building: &mut crate::world::Building, items: &crate::type_::ItemStore) {
        match self {
            Self::StackConveyor(state) => state.after_read(building,items),
            Self::Duct(s) => s.current = building.items.as_ref().unwrap().first(items),
            Self::OverflowGate => building.items.as_mut().unwrap().clear(),
            _ => {}
        }
    }
}
