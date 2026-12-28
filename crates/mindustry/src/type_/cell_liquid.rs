// Source: core/src/mindustry/type/CellLiquid.java
use crate::{
    ContentId, TilePosition,
    arc::{graphics::Color, math::geom::Geometry},
};
use std::io;

/// CellLiquid's extension fields. Stored alongside Liquid in the content object.
#[derive(Clone, Debug)]
pub struct CellLiquid {
    pub color_from: Color,
    pub color_to: Color,
    pub cells: i32,
    pub spread_target: Option<ContentId>,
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
    fn nearby(&self, tile: TilePosition, dx: i32, dy: i32) -> Option<TilePosition>;
    fn building_liquid(&self, tile: TilePosition, liquid: ContentId) -> Option<f32>;
    fn remove_building_liquid(&mut self, tile: TilePosition, liquid: ContentId, amount: f32);
    fn deposit(
        &mut self,
        source: TilePosition,
        target: TilePosition,
        liquid: ContentId,
        amount: f32,
    ) -> io::Result<()>;
    fn damage_building(&mut self, tile: TilePosition, amount: f32) -> io::Result<()>;
    fn puddle(&self, tile: TilePosition) -> Option<(ContentId, f32)>;
    fn subtract_puddle(&mut self, tile: TilePosition, amount: f32);
    fn add_puddle_liquid(&mut self, tile: TilePosition, amount: f32);
    fn remove_puddle(&mut self, tile: TilePosition);
    fn neoplasm_reacted(&mut self) -> io::Result<()>;
}
impl CellLiquid {
    pub fn react(&self, other: ContentId, amount: f32) -> f32 {
        if Some(other) == self.spread_target {
            amount
        } else {
            0.0
        }
    }
    pub fn update(
        &self,
        world: &mut impl CellLiquidWorld,
        tile: TilePosition,
        liquid: ContentId,
        amount: f32,
        max_liquid: f32,
        delta: f32,
        fire_enabled: bool,
        neoplasm: ContentId,
    ) -> io::Result<()> {
        if !fire_enabled {
            return Ok(());
        }
        let Some(target) = self.spread_target else {
            return Ok(());
        };
        let scaling = (amount / max_liquid).clamp(0.0, 1.0).powf(2.0);
        let mut reacted = false;
        for point in Geometry::D4C {
            if let Some(other) = world.nearby(tile, point.x, point.y) {
                if let Some(stored) = world.building_liquid(other, target).filter(|&v| v > 0.0001) {
                    let converted = stored.min(self.max_spread * delta * scaling);
                    world.remove_building_liquid(other, target, converted * self.remove_scaling);
                    world.deposit(other, other, liquid, converted * self.spread_conversion)?;
                    reacted = true;
                }
            }
        }
        if self.spread_damage > 0.0 {
            if let Some(stored) = world.building_liquid(tile, target).filter(|&v| v > 0.0001) {
                reacted = true;
                let spread = (stored * self.spread_conversion).min(self.max_spread * delta) / 2.0;
                for point in Geometry::D4 {
                    if let Some(other) = world.nearby(tile, point.x, point.y) {
                        world.deposit(other, tile, liquid, spread)?;
                    }
                }
                world.damage_building(tile, self.spread_damage * delta * scaling)?;
            }
        }
        for point in Geometry::D4 {
            if let Some(other) = world.nearby(tile, point.x, point.y) {
                if let Some((other_liquid, other_amount)) = world.puddle(other) {
                    if other_liquid == target {
                        let converted = other_amount.min(
                            (self.max_spread * delta * scaling).max(other_amount * 0.25 * scaling),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct World {
        building_liquids: HashMap<(TilePosition, ContentId), f32>,
        removed: Vec<(TilePosition, ContentId, f32)>,
        deposits: Vec<(TilePosition, TilePosition, ContentId, f32)>,
    }

    impl CellLiquidWorld for World {
        fn nearby(&self, tile: TilePosition, dx: i32, dy: i32) -> Option<TilePosition> {
            Some(tile + dx + dy * 100)
        }
        fn building_liquid(&self, tile: TilePosition, liquid: ContentId) -> Option<f32> {
            self.building_liquids.get(&(tile, liquid)).copied()
        }
        fn remove_building_liquid(&mut self, tile: TilePosition, liquid: ContentId, amount: f32) {
            self.removed.push((tile, liquid, amount));
        }
        fn deposit(
            &mut self,
            source: TilePosition,
            target: TilePosition,
            liquid: ContentId,
            amount: f32,
        ) -> io::Result<()> {
            self.deposits.push((source, target, liquid, amount));
            Ok(())
        }
        fn damage_building(&mut self, _: TilePosition, _: f32) -> io::Result<()> {
            Ok(())
        }
        fn puddle(&self, _: TilePosition) -> Option<(ContentId, f32)> {
            None
        }
        fn subtract_puddle(&mut self, _: TilePosition, _: f32) {}
        fn add_puddle_liquid(&mut self, _: TilePosition, _: f32) {}
        fn remove_puddle(&mut self, _: TilePosition) {}
        fn neoplasm_reacted(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn building_spread_converts_the_center_after_adjacent_tiles() {
        let liquid = CellLiquid {
            spread_target: Some(1),
            spread_damage: 0.0,
            ..CellLiquid::default()
        };
        let mut world = World::default();
        world.building_liquids.insert((1, 1), 0.5);
        world.building_liquids.insert((0, 1), 10.0);

        liquid
            .update(&mut world, 0, 2, 70.0, 70.0, 1.0, true, 99)
            .unwrap();

        assert_eq!(world.removed, [(1, 1, 0.125), (0, 1, 0.1875)]);
        assert_eq!(world.deposits, [(1, 1, 2, 0.6), (0, 0, 2, 0.75 * 1.2)]);
    }
}
