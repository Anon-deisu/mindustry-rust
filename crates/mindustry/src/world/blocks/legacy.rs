// Source: core/src/mindustry/world/blocks/legacy/LegacyBlock.java
// Source: core/src/mindustry/world/blocks/legacy/LegacyMechPad.java
// Source: core/src/mindustry/world/blocks/legacy/LegacyUnitFactory.java
// Source: core/src/mindustry/world/blocks/legacy/LegacyCommandCenter.java
//! Compatibility definitions. Their buildings inherit ordinary Building state;
//! the obsolete subclass fields are consumed only while loading older maps.
use crate::{
    content::Blocks,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess},
    game::team::DERELICT,
    io::data::Reads,
    world::{Block, TileRef, blocks::defense::block_unit_world},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub enum LegacyDefinition {
    Block,
    MechPad,
    UnitFactory { replacement: Option<ContentRef> },
    CommandCenter,
}

impl LegacyDefinition {
    /// Constructors run before user fields and inherited Block.init.
    pub fn apply(self, block: &mut Block) {
        block.in_editor = false;
        block.generate_icons = false;
        block.subclass = Some(
            match &self {
                Self::Block => "LegacyBlock",
                Self::MechPad => {
                    block.update = true;
                    block.has_power = true;
                    "LegacyMechPad"
                }
                Self::UnitFactory { .. } => {
                    block.update = true;
                    block.has_power = true;
                    block.has_items = true;
                    block.solid = false;
                    "LegacyUnitFactory"
                }
                Self::CommandCenter => {
                    block.update = true;
                    "LegacyCommandCenter"
                }
            }
            .into(),
        );
        block.legacy = Some(self);
    }

    /// Called after Building.read/readBase, with the original subclass revision.
    pub fn read_saved<R: Read>(&self, input: &mut Reads<R>, revision: u8) -> io::Result<()> {
        match self {
            Self::Block => {}
            Self::MechPad => {
                input.read_f32()?;
                input.read_f32()?;
                input.read_f32()?;
            }
            Self::UnitFactory { .. } => {
                input.read_f32()?;
                if revision == 0 {
                    input.read_i32()?;
                }
            }
            Self::CommandCenter => {
                input.read_i8()?;
            }
        }
        Ok(())
    }

    /// MechPad and UnitFactory do not override Java write; do not synthesize
    /// obsolete fields to make their historical read layout symmetrical.
    pub fn write_saved<W: Write + ?Sized>(&self, output: &mut W) -> io::Result<()> {
        if matches!(self, Self::CommandCenter) {
            output.write_all(&[0])?;
        }
        Ok(())
    }

    /// World.endMapLoad calls removeSelf on the current original Tile, including
    /// multiblock proxies, before its ordinary updateProximity branch.
    pub fn remove_self(
        self,
        world: &mut World,
        tile: &TileRef,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let (replacement, team, rotation) = match self {
            Self::UnitFactory { replacement } => {
                let (team, rotation) = match &world.resolve_tile(tile).build {
                    Some(reference) => {
                        let building = block_unit_world::resolve_building(
                            world, access, reference, None, None,
                        );
                        (building.team, building.rotation)
                    }
                    None => (DERELICT, 0),
                };
                (replacement.unwrap(), team, rotation)
            }
            _ => (world.block_ref(Blocks::AIR), DERELICT, 0),
        };
        world.set_block_on_tile(
            tile,
            replacement,
            team,
            rotation,
            combat,
            access,
            frame,
            None,
        )?;
        Ok(())
    }
}
