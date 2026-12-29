// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
use super::runtime::LogisticsState;
use std::io::{self, Read, Write};
impl LogisticsState {
    pub fn remap_liquid_ids(
        &mut self,
        map: impl FnOnce(crate::ContentId) -> Option<crate::ContentId>,
    ) {
        if let Self::LiquidSource(state) = self {
            state.source = state.source.and_then(map);
        }
    }

    pub fn remap_item_ids(
        &mut self,
        mut map: impl FnMut(crate::ContentId) -> Option<crate::ContentId>,
    ) {
        match self {
            Self::ItemSource(s) => s.output_item = s.output_item.and_then(map),
            Self::StackConveyor(s) => s.last_item = s.last_item.and_then(map),
            // Both Java buffers keep packed longs intact while the save's
            // temporary content mapper is active. poll resolves the item later.
            Self::BufferedItemBridge(_) | Self::Junction(_) => {}
            Self::Unloader(s) => s.sort_item = s.sort_item.and_then(map),
            Self::DirectionalUnloader(s) => s.unload_item = s.unload_item.and_then(map),
            Self::Conveyor(s) => {
                for item in &mut s.ids[..s.len] {
                    *item = map(*item).unwrap_or(-1);
                }
            }
            Self::Sorter(s) => s.sort_item = s.sort_item.and_then(map),
            Self::Router(s) => s.last_item = s.last_item.and_then(map),
            Self::LandingPad(s) => {
                s.config = s.config.and_then(&mut map);
                s.arriving = s.arriving.and_then(map);
            }
            Self::Duct(s) => s.current = s.current.and_then(map),
            Self::DuctRouter(s) => {
                s.current = s.current.and_then(&mut map);
                s.sort_item = s.sort_item.and_then(map);
            }
            Self::StackRouter(s) => {
                s.router.current = s.router.current.and_then(&mut map);
                s.router.sort_item = s.router.sort_item.and_then(map);
            }
            Self::DuctJunction(s) => {
                for item in &mut s.item_data {
                    *item = item.and_then(&mut map);
                }
            }
            Self::OverflowDuct(s) => s.current = s.current.and_then(map),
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
            | Self::DirectionBridge(_)
            | Self::DuctBridge(_)
            | Self::DirectionLiquidBridge(_) => {}
        }
        Ok(self.revision())
    }
    pub fn read_saved(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        match self {
            Self::LiquidSource(state) => state.read(input, revision)?,
            Self::ItemSource(state) => state.read(input)?,
            Self::ItemVoid(_) => {}
            Self::StackConveyor(state) => state.read(input)?,
            Self::MassDriver(state) => state.read(input)?,
            Self::LaunchPad(state) => state.read(input, revision)?,
            Self::LandingPad(state) => state.read(input, revision)?,
            Self::Accelerator(state) => state.read(input, revision)?,
            Self::Conveyor(s) => s.read(input, revision)?,
            Self::Duct(s) => s.read(input, revision, None)?,
            Self::DuctRouter(s) => s.read(input, revision)?,
            Self::StackRouter(s) => s.router.read(input, revision)?,
            Self::DuctJunction(s) => s.read(input)?,
            Self::Junction(s) => s.read(input, revision)?,
            Self::Sorter(s) => {
                s.read_current(input)?;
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
            Self::Unloader(s) => s.read(input, revision)?,
            Self::DirectionalUnloader(s) => s.read(input)?,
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
            | Self::DirectionBridge(_)
            | Self::DuctBridge(_)
            | Self::DirectionLiquidBridge(_) => {}
        }
        Ok(())
    }
    pub fn after_saved_read(&mut self, building: &mut crate::world::Building) {
        match self {
            Self::StackConveyor(state) => state.after_read(building),
            Self::Duct(s) => s.current = building.items.as_ref().unwrap().first(),
            Self::OverflowGate => building.items.as_mut().unwrap().clear(),
            _ => {}
        }
    }
}
