// Source: core/src/mindustry/logic/LExecutor.java (checkMapArea/setMapArea)
// Source: core/src/mindustry/core/World.java (checkMapArea)
// Source: core/src/mindustry/core/Renderer.java (updateAllDarkness)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{UnitCombatAccess, UnitWorld},
    graphics::minimap_renderer::MinimapWorld,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::blocks::defense::block_unit_world,
};
use std::io;

impl World {
    /// World.checkMapArea visits the original present-team membership order.
    /// checkAllowUpdate does not invoke callbacks or remove group members.
    pub fn check_map_area(
        &mut self,
        units: &mut UnitWorld,
        frame: &UnitFrameContext<'_, '_>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) {
        let previous = crate::arc::math::geom::Rect::new(
            x as f32, y as f32, width as f32, height as f32,
        );
        let mut access = UnitCombatAccess::new(units);
        for &team in &frame.state.teams.present {
            let index = frame.state.teams.get(team).unwrap().building_index.clone();
            let mut cursor = 0;
            while cursor < index.borrow().buildings.len() {
                let id = index.borrow().buildings[cursor];
                let reference = self.buildings[&id].object_ref();
                let reset = {
                    let building = self.resolve_building_ref(access.world, &reference, None);
                    !building.enabled
                        && self.resolve_block(&building.block).auto_reset_enabled
                        && !previous.contains(building.tile_x() as f32, building.tile_y() as f32)
                };
                if reset {
                    self.resolve_building_ref_mut(access.world, &reference, None).enabled = true;
                }
                block_unit_world::check_allow_update(self, &mut access, frame, &reference, None, None);
                cursor += 1;
            }
        }
    }
}

/// The original renderer operation writes the current darkness framebuffer,
/// then refreshes the same minimap pixmap used by the HUD and save previews.
fn update_all_darkness(world: &World, frame: &mut UnitFrameContext<'_, '_>) -> io::Result<()> {
    if !frame.services.headless {
        let rules = &frame.state.rules;
        let planets = &*frame.services.planets;
        let darkness = |world: &World, x, y| match rules.sector {
            Some(sector) => {
                let planet = &planets[sector.planet as usize];
                world.get_darkness_sector(
                    x, y, rules, &planet.sectors[sector.id as usize], planet,
                )
            }
            None => world.get_darkness(x, y, rules),
        };
        frame.services.blocks.as_deref_mut().unwrap().update_darkness(world, rules, darkness)?;
        frame.services.minimap.as_deref_mut().unwrap().update_all(&MinimapWorld {
            world,
            rules,
            darkness: &|x, y| darkness(world, x, y),
        });
    }
    Ok(())
}

/// Returns whether the normalized requested area is already in effect. Query
/// mode has no side effects; the two mutation branches retain source ordering.
pub fn check_map_area(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    set: bool,
) -> io::Result<bool> {
    let x = x.max(0);
    let y = y.max(0);
    let width = width.min(world.width());
    let height = height.min(world.height());
    let full = x == 0 && y == 0 && width == world.width() && height == world.height();
    if frame.state.rules.limit_map_area {
        let rules = &frame.state.rules;
        if rules.limit_x == x && rules.limit_y == y
            && rules.limit_width == width && rules.limit_height == height
        {
            return Ok(true);
        } else if full && set {
            let previous = (rules.limit_x, rules.limit_y, rules.limit_width, rules.limit_height);
            frame.state.rules.limit_map_area = false;
            update_all_darkness(world, frame)?;
            world.check_map_area(units, frame, previous.0, previous.1, previous.2, previous.3);
            return Ok(false);
        }
    } else if full {
        return Ok(true);
    }
    if set {
        let rules = &mut frame.state.rules;
        let previous = if rules.limit_map_area {
            (rules.limit_x, rules.limit_y, rules.limit_width, rules.limit_height)
        } else {
            (-1, -1, 0, 0)
        };
        rules.limit_map_area = true;
        rules.limit_x = x;
        rules.limit_y = y;
        rules.limit_width = width;
        rules.limit_height = height;
        world.check_map_area(units, frame, previous.0, previous.1, previous.2, previous.3);
        update_all_darkness(world, frame)?;
    }
    Ok(false)
}

/// Generated Call.setMapArea invokes its local body before serializing the
/// original (not normalized) arguments to the reliable server-authored packet.
pub fn call_set_map_area(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::SetMapArea) {
        check_map_area(world, units, frame, x, y, width, height, true)?;
    }
    if frame.services.net.transmits(RpcId::SetMapArea) {
        let packet = RpcPacket::new(RpcId::SetMapArea, |output| {
            output.write_i32(x)?;
            output.write_i32(y)?;
            output.write_i32(width)?;
            output.write_i32(height)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

/// Receive the already-authorized server packet at its actual delivery point.
pub fn read_set_map_area(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (x, y, width, height) = packet.read(|input| {
        Ok((input.read_i32()?, input.read_i32()?, input.read_i32()?, input.read_i32()?))
    })?;
    check_map_area(world, units, frame, x, y, width, height, true)?;
    Ok(())
}
