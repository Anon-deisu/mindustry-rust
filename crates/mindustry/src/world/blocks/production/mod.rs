pub mod attribute_crafter;
pub mod beam_drill;
pub mod burst_drill;
pub mod drill;
pub mod fracker;
pub mod generic_crafter;
pub mod heat_crafter;
pub mod incinerator;
pub mod item_incinerator;
pub mod plan_render;
pub mod pump;
pub mod render;
pub mod runtime;
pub mod separator;
pub mod single_block_producer;
pub mod solid_pump;
pub mod stats;
pub mod wall_crafter;

pub use attribute_crafter::{AttributeCrafter, AttributeCrafterBuild};
pub use beam_drill::{BeamDrill, BeamDrillBuild, BeamDrillState};
pub use burst_drill::{BurstDrill, BurstDrillBuild};
pub use drill::{Drill, DrillBuild, OreSample};
pub use fracker::{Fracker, FrackerBuild};
pub use generic_crafter::{CrafterModifiers, GenericCrafter, GenericCrafterBuild};
pub use heat_crafter::{HeatCrafter, HeatCrafterBuild};
pub use incinerator::{Incinerator, IncineratorBuild};
pub use item_incinerator::{ItemIncinerator, ItemIncineratorBuild};
pub use pump::{Pump, PumpBuild};
pub use runtime::{ProductionBlock, ProductionRuntime};
pub use separator::{Separator, SeparatorBuild};
pub use single_block_producer::SingleBlockProducer;
pub use solid_pump::{SolidPump, SolidPumpBuild};
pub use wall_crafter::{WallCrafter, WallCrafterBuild, WallCrafterState};

use crate::{ContentId, world::Building};

/// Operations supplied by the world update loop; storage remains in `Building`.
pub trait ProductionContext {
    fn block(&self, content: &crate::ctype::ContentRef) -> &crate::world::Block;
    fn wall_drop(&self, tile: &crate::world::TileRef) -> Option<crate::type_::ItemRef>;
    fn environment_attribute(&self, attribute: usize) -> f32;
    fn consume(&mut self, building: &mut Building);
    fn produced(
        &mut self,
        building: &mut Building,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) -> std::io::Result<()>;
    fn burst_drill_effect(
        &mut self,
        building: &Building,
        shake: f32,
        pitch_range: f32,
        volume: f32,
        spread: f32,
        item: &crate::type_::ItemRef,
    );
    fn wall_drill_effect(
        &mut self,
        building: &Building,
        tile: &crate::world::TileRef,
        x: f32,
        y: f32,
        spread: f32,
    );
    fn timer(&mut self, building: &mut Building, index: usize, interval: f32) -> bool;
    fn offload(&mut self, building: &mut BuildingLease, item: &crate::ctype::ContentRef) -> std::io::Result<()>;
    fn dump(
        &mut self,
        building: &mut BuildingLease,
        item: Option<&crate::ctype::ContentRef>,
    ) -> std::io::Result<bool>;
    fn dump_liquid(
        &mut self,
        building: &mut BuildingLease,
        liquid: crate::ctype::ContentRef,
        scaling: f32,
        direction: i32,
    ) -> std::io::Result<()>;
    fn dump_timer(&mut self, building: &Building, interval: f32) -> bool;
    fn dump_timer_building(&mut self, building: &mut Building, interval: f32) -> bool {
        self.dump_timer(building, interval)
    }
    fn was_visible(&self, building: &Building) -> bool;
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool;
    fn chance(&mut self, chance: f64) -> bool;
    fn effect(
        &mut self,
        building: &Building,
        effect: ProductionEffect,
        spread: f32,
        item: Option<&crate::type_::ItemRef>,
    );
}

/// Owns the unique building during a production update. World interactions
/// pass the actual detached building through the canonical transfer resolver.
pub struct BuildingLease(Option<Building>);
impl BuildingLease {
    pub fn new(building: Building) -> Self {
        Self(Some(building))
    }
    pub fn take(&mut self) -> Building {
        self.0.take().unwrap()
    }
    pub fn put(&mut self, building: Building) {
        self.0 = Some(building);
    }
    pub fn into_building(mut self) -> Building {
        self.take()
    }
}
impl std::ops::Deref for BuildingLease {
    type Target = Building;
    fn deref(&self) -> &Building {
        self.0.as_ref().unwrap()
    }
}
impl std::ops::DerefMut for BuildingLease {
    fn deref_mut(&mut self) -> &mut Building {
        self.0.as_mut().unwrap()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionEffect {
    Craft,
    Update,
    Drill,
    Incinerate,
}

pub(crate) fn approach(value: f32, target: f32, amount: f32) -> f32 {
    crate::arc::math::Mathf::approach(value, target, amount)
}

pub(crate) fn lerp_delta(value: f32, target: f32, alpha: f32, delta: f32) -> f32 {
    crate::arc::math::Mathf::lerp_delta(value, target, alpha, delta)
}

pub(crate) fn read_f32(read: &mut (impl std::io::Read + ?Sized)) -> std::io::Result<f32> {
    let mut bytes = [0; 4];
    read.read_exact(&mut bytes)?;
    Ok(f32::from_be_bytes(bytes))
}
