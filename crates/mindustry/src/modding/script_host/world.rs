// Source: core/src/mindustry/core/World.java
use super::{GameHost, HostError, HostReference, HostValue};
use crate::{core::World, world::Tile};

impl GameHost<'_> {
    pub(super) fn world_field(&self, name: &str) -> Result<HostValue, HostError> {
        let world = &self.logic.world;
        Ok(HostValue::Number(match name {
            "width" => world.width().into(),
            "height" => world.height().into(),
            "tileSize" => crate::world::TILE_SIZE.into(),
            "tileChanges" => world.tile_changes.into(),
            "floorChanges" => world.floor_changes.into(),
            _ => return Err(HostError::new(format!("Unknown World field '{name}'"))),
        }))
    }

    pub(super) fn world_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Object, Undefined};
        let world = &mut self.logic.world;
        let rules = &self.logic.state.rules;
        let tile = |tile: Option<&Tile>| tile.map_or(Null, |tile| Self::tile_value(tile.object_ref()));
        let build = |tile: Option<&Tile>| {
            tile.and_then(|tile| tile.build.as_ref()).map_or(Null, Self::building_value)
        };
        Ok(match (name, args) {
            ("width", []) => Number(world.width().into()),
            ("height", []) => Number(world.height().into()),
            ("unitWidth", []) => Number(world.unit_width().into()),
            ("unitHeight", []) => Number(world.unit_height().into()),
            ("isInvalidMap", []) => Bool(world.is_invalid_map()),
            ("isGenerating", []) => Bool(world.is_generating()),
            ("setGenerating", [Bool(value)]) => {
                world.set_generating(*value);
                Undefined
            }
            ("conv", [Number(coord)]) => Number(World::conv(*coord as f32).into()),
            ("unconv", [Number(coord)]) => Number(World::unconv(*coord as f32).into()),
            ("toTile", [Number(coord)]) => Number(World::to_tile(*coord as f32).into()),
            ("tile", [Number(pos)]) => tile(world.tile_at(*pos as i32)),
            ("build", [Number(pos)]) => build(world.tile_at(*pos as i32)),
            ("tileWorld", [Number(x), Number(y)]) => tile(world.tile_world(*x as f32, *y as f32)),
            ("buildWorld", [Number(x), Number(y)]) => build(world.tile_world(*x as f32, *y as f32)),
            ("buildWorld", [Object(pos)]) => match &pos.reference {
                Some(HostReference::Tile(tile)) => {
                    let tile = world.resolve_tile(tile);
                    let block = world.resolve_block(&tile.block);
                    build(world.tile_world(tile.drawx(block), tile.drawy(block)))
                }
                _ => return Err(HostError::new("Expected Tile position")),
            },
            ("getQuadBounds", []) => {
                let rect = world.get_quad_bounds();
                HostValue::Array([rect.x, rect.y, rect.width, rect.height]
                    .into_iter().map(|value| Number(value.into())).collect())
            }
            (
                method @ ("raycast" | "raycastEach" | "raycastEachWorld"
                    | "raycastEachNoDiagonal" | "raycastEachNoDiagonalWorld"),
                [Number(x1), Number(y1), Number(x2), Number(y2)],
            ) => {
                // Callbacks execute in the realm after this host borrow returns.
                let mut points = Vec::new();
                let visit = |x: i32, y: i32| {
                    points.push(Number(x.into()));
                    points.push(Number(y.into()));
                    false
                };
                let world_coords = method.ends_with("World");
                let [x1, y1, x2, y2] = [*x1, *y1, *x2, *y2].map(|coord| {
                    if world_coords { World::to_tile(coord as f32) } else { coord as i32 }
                });
                if method.starts_with("raycastEachNoDiagonal") {
                    World::raycast_each_no_diagonal(x1, y1, x2, y2, visit);
                } else {
                    World::raycast_each(x1, y1, x2, y2, visit);
                }
                HostValue::Array(points)
            }
            ("floorWorld", [Number(x), Number(y)]) => {
                Self::block_value(&world.floor_world(*x as f32, *y as f32))
            }
            ("getWallDarkness", [Object(reference)]) => {
                let tile = world.resolve_tile(reference.tile()?);
                Number(world.wall_darkness_with_rules(tile, rules).into())
            }
            (method, [Number(x), Number(y)]) => {
                let (x, y) = (*x as i32, *y as i32);
                match method {
                    "tile" => tile(world.tile(x, y)),
                    "tileBuilding" => tile(world.tile_building(x, y)),
                    "rawTile" => {
                        let raw = world.tile(x, y).ok_or_else(|| {
                            HostError::new(format!(
                                "{x}, {y} out of bounds: width={}, height={}",
                                world.width(), world.height()
                            ))
                        })?;
                        Self::tile_value(raw.object_ref())
                    }
                    "build" => build(world.tile(x, y)),
                    "floor" => Self::block_value(&world.floor_at(x, y)),
                    "solid" => Bool(world.solid(x, y)),
                    "passable" => Bool(world.passable(x, y)),
                    "wallSolid" => Bool(world.wall_solid(x, y)),
                    "wallSolidFull" => Bool(world.wall_solid_full(x, y)),
                    "isAccessible" => Bool(world.is_accessible(x, y)),
                    "isInMapArea" => Bool(world.is_in_map_area(x, y, rules)),
                    "getDarkness" => Number(world.get_darkness(x, y, rules).into()),
                    "packArray" => Number(world.pack_array(x, y).into()),
                    _ => return Err(HostError::new(format!("Unknown World method '{name}'"))),
                }
            }
            _ => return Err(HostError::new(format!("No matching World method '{name}'"))),
        })
    }
}
