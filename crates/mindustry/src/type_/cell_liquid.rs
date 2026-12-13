// Source: core/src/mindustry/type/CellLiquid.java
use crate::{TilePosition, arc::graphics::Color, ctype::ContentRef};
use std::io;

/// CellLiquid's extension fields. Stored alongside Liquid in the content object.
#[derive(Clone, Debug)]
pub struct CellLiquid {
    pub color_from: Color,
    pub color_to: Color,
    pub cells: i32,
    pub spread_target: Option<ContentRef>,
    pub max_spread: f32,
    pub spread_conversion: f32,
    pub spread_damage: f32,
    pub remove_scaling: f32,
}
impl Default for CellLiquid {
    fn default() -> Self {
        Self {
            color_from: Color::WHITE,
            color_to: Color::WHITE,
            cells: 6,
            spread_target: None,
            max_spread: 0.75,
            spread_conversion: 1.2,
            spread_damage: 0.11,
            remove_scaling: 0.25,
        }
    }
}

/// Operations used by CellLiquid's source update, supplied by the world/puddle owner.
pub trait CellLiquidWorld {
    fn cell(&self, liquid: &ContentRef) -> &CellLiquid;
    fn nearby(&self, tile: TilePosition, dx: i32, dy: i32) -> Option<TilePosition>;
    fn building_liquid(&self, tile: TilePosition, liquid: &ContentRef) -> Option<f32>;
    fn remove_building_liquid(&mut self, tile: TilePosition, liquid: &ContentRef, amount: f32);
    fn deposit(
        &mut self,
        source: TilePosition,
        target: TilePosition,
        liquid: &ContentRef,
        amount: f32,
    ) -> io::Result<()>;
    fn damage_building(&mut self, tile: TilePosition, amount: f32) -> io::Result<()>;
    fn puddle(&self, tile: TilePosition) -> Option<(ContentRef, f32)>;
    fn subtract_puddle(&mut self, tile: TilePosition, amount: f32);
    fn add_puddle_liquid(&mut self, tile: TilePosition, amount: f32);
    fn remove_puddle(&mut self, tile: TilePosition);
    fn neoplasm_reacted(&mut self) -> io::Result<()>;
}
impl CellLiquid {
    pub fn react(&self, other: &ContentRef, amount: f32) -> f32 {
        if Some(other) == self.spread_target.as_ref() {
            amount
        } else {
            0.0
        }
    }
    pub fn update(
        world: &mut impl CellLiquidWorld,
        tile: TilePosition,
        liquid: &ContentRef,
        amount: f32,
        max_liquid: f32,
        delta: f32,
        fire_enabled: bool,
        neoplasm: &ContentRef,
    ) -> io::Result<()> {
        if !fire_enabled {
            return Ok(());
        }
        if world.cell(liquid).spread_target.is_none() {
            return Ok(());
        }
        let scaling = (amount / max_liquid).clamp(0.0, 1.0).powf(2.0);
        let mut reacted = false;
        const D4: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        for (dx, dy) in D4.into_iter().chain([(0, 0)]) {
            if let Some(other) = world.nearby(tile, dx, dy) {
                if let Some(stored) = world.building_liquid(other, world.cell(liquid).spread_target.as_ref().unwrap()).filter(|&v| v > 0.0001) {
                    let converted = stored.min(world.cell(liquid).max_spread * delta * scaling);
                    let target = world.cell(liquid).spread_target.as_ref().unwrap().clone();
                    world.remove_building_liquid(other, &target, converted * world.cell(liquid).remove_scaling);
                    world.deposit(other, other, liquid, converted * world.cell(liquid).spread_conversion)?;
                    reacted = true;
                }
            }
        }
        if world.cell(liquid).spread_damage > 0.0 {
            if let Some(stored) = world.building_liquid(tile, world.cell(liquid).spread_target.as_ref().unwrap()).filter(|&v| v > 0.0001) {
                reacted = true;
                let spread = (stored * world.cell(liquid).spread_conversion).min(world.cell(liquid).max_spread * delta) / 2.0;
                for (dx, dy) in D4 {
                    if let Some(other) = world.nearby(tile, dx, dy) {
                        world.deposit(other, tile, liquid, spread)?;
                    }
                }
                world.damage_building(tile, world.cell(liquid).spread_damage * delta * scaling)?;
            }
        }
        for (dx, dy) in D4 {
            if let Some(other) = world.nearby(tile, dx, dy) {
                if let Some((other_liquid, other_amount)) = world.puddle(other) {
                    if Some(&other_liquid) == world.cell(liquid).spread_target.as_ref() {
                        let converted = other_amount.min(
                            (world.cell(liquid).max_spread * delta * scaling).max(other_amount * 0.25 * scaling),
                        );
                        world.subtract_puddle(other, converted);
                        world.add_puddle_liquid(tile, converted);
                        reacted = true;
                        if other_amount - converted <= max_liquid / 3.0 {
                            world.remove_puddle(other);
                            world.deposit(tile, other, liquid, converted.max(max_liquid / 3.0))?;
                        }
                    }
                }
            }
        }
        if reacted && liquid == neoplasm {
            world.neoplasm_reacted()?;
        }
        Ok(())
    }
}
