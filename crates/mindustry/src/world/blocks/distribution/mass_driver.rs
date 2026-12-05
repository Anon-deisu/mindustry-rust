// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
use super::runtime::LogisticsState;
use crate::{
    ContentId, TeamId, TilePosition,
    arc::math::{Angles, Mathf, Vec2},
    core::World,
    entities::{UnitWorld, bullet::mass_driver_bolt::MassDriverBolt},
    graphics::{DrawList, Drawf, Layer, Pal, draw::RegionSource},
    world::{
        Block, Building, BuildingRef, ItemContext,
        building_ref::{self, BuildingRefTarget},
    },
};
use std::io::{self, Read, Write};

pub type DriverBuildingRef = BuildingRef;

/// Strong references retain the exact Building object, including when it is
/// moved into a payload or retired after replacement. Cargo remains on Bullet.
#[derive(Clone, Debug)]
pub struct DriverBulletData {
    pub from: DriverBuildingRef,
    pub to: DriverBuildingRef,
    pub items: Vec<i32>,
}

#[derive(Clone, Debug)]
pub struct MassDriver {
    pub range: f32,
    pub rotate_speed: f32,
    pub translation: f32,
    pub min_distribute: i32,
    pub knockback: f32,
    pub reload: f32,
    pub bullet: MassDriverBolt,
    pub bullet_speed: f32,
    pub bullet_lifetime: f32,
    pub shoot_effect: String,
    pub smoke_effect: String,
    pub receive_effect: String,
    pub shoot_sound: String,
    pub receive_sound: String,
    pub shoot_sound_volume: f32,
    pub shake: f32,
}
impl Default for MassDriver {
    fn default() -> Self {
        Self {
            range: 0.0,
            rotate_speed: 5.0,
            translation: 7.0,
            min_distribute: 10,
            knockback: 4.0,
            reload: 100.0,
            bullet: MassDriverBolt::new(),
            bullet_speed: 5.5,
            bullet_lifetime: 200.0,
            shoot_effect: "shootBig2".into(),
            smoke_effect: "shootBigSmoke2".into(),
            receive_effect: "mineBig".into(),
            shoot_sound: "massdriver".into(),
            receive_sound: "massdriverReceive".into(),
            shoot_sound_volume: 0.5,
            shake: 3.0,
        }
    }
}
impl MassDriver {
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.configurable = true;
        block.has_items = true;
        block.has_power = true;
        block.outline_icon = true;
        block.sync = true;
        block.env_enabled |= crate::world::meta::env::SPACE;
    }
    pub fn state(world: &World, position: TilePosition) -> Option<&MassDriverBuild> {
        match world.logistics.states.get(&position) {
            Some(LogisticsState::MassDriver(state)) => Some(state),
            _ => None,
        }
    }
    pub fn state_mut(world: &mut World, position: TilePosition) -> Option<&mut MassDriverBuild> {
        match world.logistics.states.get_mut(&position) {
            Some(LogisticsState::MassDriver(state)) => Some(state),
            _ => None,
        }
    }
    /// selected is the live configuration selection only while its panel is shown.
    pub fn draw_place(
        &self,
        block: &Block,
        tile_x: i32,
        tile_y: i32,
        selected: Option<&Building>,
        time: f32,
        draw: &mut DrawList,
    ) {
        let x = tile_x as f32 * crate::world::TILE_SIZE;
        let y = tile_y as f32 * crate::world::TILE_SIZE;
        Drawf::dash_circle(draw, x, y, self.range, Pal::ACCENT);
        let Some(selected) = selected else {
            return;
        };
        let distance = ((selected.x - x).powi(2) + (selected.y - y).powi(2)).sqrt();
        if selected.block != block.reference() || !(distance <= self.range) {
            return;
        }
        let sin = Mathf::absin(time, 6.0, 1.0);
        let mut offset = Vec2::new(x + block.offset - selected.x, y + block.offset - selected.y);
        offset.limit((block.size as f32 / 2.0 + 1.0) * crate::world::TILE_SIZE + sin + 0.5);
        let (x1, y1, x2, y2) = (
            selected.x + offset.x,
            selected.y + offset.y,
            x - offset.x,
            y - offset.y,
        );
        let segments = (distance / crate::world::TILE_SIZE) as i32;
        for (stroke, color) in [(4.0, Pal::GRAY), (2.0, Pal::PLACING)] {
            draw.stroke = stroke;
            draw.color = color;
            for i in (0..segments).step_by(2) {
                let a = i as f32 / segments as f32;
                let b = (i as f32 + 1.0) / segments as f32;
                draw.line(
                    [Mathf::lerp(x1, x2, a), Mathf::lerp(y1, y2, a)],
                    [Mathf::lerp(x1, x2, b), Mathf::lerp(y1, y2, b)],
                );
            }
        }
        draw.reset();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum DriverState {
    #[default]
    Idle = 0,
    Accepting = 1,
    Shooting = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverConfigureTap {
    Configure { link: TilePosition, deselect: bool },
    Continue,
}

#[derive(Clone, Debug)]
pub struct MassDriverBuild {
    pub link: TilePosition,
    pub rotation: f32,
    pub reload_counter: f32,
    pub state: DriverState,
    pub waiting_shooters: Vec<DriverBuildingRef>,
}
impl Default for MassDriverBuild {
    fn default() -> Self {
        Self {
            link: -1,
            rotation: 90.0,
            reload_counter: 0.0,
            state: DriverState::Idle,
            waiting_shooters: Vec::new(),
        }
    }
}

/// The overload in MassDriver.fire supplies damage and velocity/lifetime
/// multipliers to its own MassDriverBolt, not a generic payload projectile.
#[derive(Clone, Debug)]
pub struct DriverShot {
    pub data: DriverBulletData,
    pub team: TeamId,
    pub block: crate::ctype::ContentRef,
    pub source_x: f32,
    pub source_y: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub damage: f32,
    pub velocity_scale: f32,
    pub lifetime_scale: f32,
}

pub trait MassDriverFireContext {
    fn item_context(&self) -> ItemContext<'_>;
    /// Resolves the exact object through World, unit/build payloads and retired
    /// owners. Only the first invalid queued shooter is discarded each tick.
    fn building_position(&self, world: &World, reference: &DriverBuildingRef) -> [f32; 2];
    /// Create the real MassDriverBolt with its DriverBulletData, then emit shoot
    /// effect, smoke, shake and the randomized sound in that source order.
    fn fire(&mut self, world: &mut World, shot: DriverShot) -> io::Result<()>;
    /// Schedule on the canonical Time.run queue, independent of building ticks.
    fn schedule_release(&mut self, world: &mut World, delay: f32, release: DriverRelease);
}

#[derive(Clone, Debug)]
pub struct DriverRelease {
    pub from: DriverBuildingRef,
    pub to: DriverBuildingRef,
}
impl DriverRelease {
    /// Time.run captures the old target object even after pickup or destruction.
    pub fn run(self, world: &mut World, units: &mut UnitWorld) {
        building_ref::with_building_ref(world, units, &self.to, |target, world, _| {
            let state = match target {
                BuildingRefTarget::Live(id) => {
                    let position = world.buildings[&id].tile;
                    MassDriver::state_mut(world, position).unwrap()
                }
                BuildingRefTarget::Payload(payload) => {
                    let LogisticsState::MassDriver(state) =
                        payload.logistics.as_deref_mut().unwrap()
                    else {
                        unreachable!()
                    };
                    state
                }
            };
            state
                .waiting_shooters
                .retain(|reference| reference != &self.from);
            state.state = DriverState::Idle;
        });
    }
}

impl MassDriverBuild {
    pub const VERSION: u8 = 0;
    pub fn current_shooter(&self) -> Option<&DriverBuildingRef> {
        self.waiting_shooters.first()
    }
    pub fn build_rotation(&self) -> f32 {
        self.rotation
    }
    pub fn progress(&self) -> f32 {
        Mathf::clamp(1.0 - self.reload_counter)
    }
    pub fn configure(&mut self, link: TilePosition) {
        self.link = link;
    }
    pub fn configure_offset(&mut self, building: &Building, offset: [i32; 2]) {
        self.link = ((building.tile_x() + offset[0]) as i16 as i32) << 16
            | (building.tile_y() + offset[1]) as i16 as u16 as i32;
    }
    pub fn config(&self, building: &Building) -> [i32; 2] {
        [
            (self.link >> 16) as i16 as i32 - building.tile_x(),
            self.link as i16 as i32 - building.tile_y(),
        ]
    }
    pub fn on_configure_build_tapped(
        &self,
        config: &MassDriver,
        building: &Building,
        other: &Building,
    ) -> DriverConfigureTap {
        if building.reference == other.reference {
            DriverConfigureTap::Configure {
                link: -1,
                deselect: self.link == -1,
            }
        } else if self.link == other.tile {
            DriverConfigureTap::Configure {
                link: -1,
                deselect: false,
            }
        } else if other.block == building.block
            && within(building, other, config.range)
            && other.team == building.team
        {
            DriverConfigureTap::Configure {
                link: other.tile,
                deselect: false,
            }
        } else {
            DriverConfigureTap::Continue
        }
    }
    pub fn link_valid(&self, config: &MassDriver, world: &World, position: TilePosition) -> bool {
        self.link_valid_building(config, world, world.build_at(position).unwrap())
    }
    pub fn link_valid_building(
        &self,
        config: &MassDriver,
        world: &World,
        building: &Building,
    ) -> bool {
        if self.link == -1 {
            return false;
        }
        world.build_at(self.link).is_some_and(|other| {
            MassDriver::state(world, other.tile).is_some()
                && other.block == building.block
                && other.team == building.team
                && within(building, other, config.range)
        })
    }
    pub fn shooter_valid(
        &self,
        config: &MassDriver,
        world: &World,
        position: TilePosition,
        reference: &DriverBuildingRef,
    ) -> bool {
        let building = world.build_at(position).unwrap();
        world
            .buildings
            .get(&reference.current_id())
            .filter(|other| other.reference == *reference)
            .is_some_and(|other| {
                // isValid() rejects detached and replaced objects before their fields
                // are consulted. The strong reference still keeps that object alive.
                !other.dead
                    && world
                        .build_at(other.tile)
                        .is_some_and(|placed| placed.reference == *reference)
                    && other.efficiency > 0.0
                    && other.block == building.block
                    && MassDriver::state(world, other.tile).is_some_and(|s| s.link == position)
                    && within(building, other, config.range)
            })
    }
    pub fn accept_item(&self, config: &MassDriver, world: &World, position: TilePosition) -> bool {
        self.accept_item_building(config, world, world.build_at(position).unwrap())
    }
    pub fn accept_item_building(
        &self,
        config: &MassDriver,
        world: &World,
        building: &Building,
    ) -> bool {
        building.items.as_ref().unwrap().total() < world.resolve_block(&building.block).item_capacity
            && self.link_valid_building(config, world, building)
    }
    pub fn fire(
        &mut self,
        definition: &crate::world::Definition<super::runtime::LogisticsBlock>,
        world: &mut World,
        position: TilePosition,
        context: &mut impl MassDriverFireContext,
    ) -> io::Result<()> {
        self.reload_counter = 1.0;
        let target = world.build_at(self.link).unwrap();
        let to = target.reference.clone();
        let (target_x, target_y) = (target.x, target.y);
        let building = world.build_at(position).unwrap();
        let capacity = world.resolve_block(&building.block).item_capacity;
        let item_count = world.item_count;
        let building = world.build_at_mut(position).unwrap();
        let mut data = DriverBulletData {
            from: building.reference.clone(),
            to,
            items: vec![0; item_count],
        };
        let mut total_used = 0;
        for (id, amount) in data.items.iter_mut().enumerate() {
            let item = id as ContentId;
            let inventory = building.items.as_mut().unwrap();
            *amount = inventory.get(item).min(capacity - total_used);
            total_used += *amount;
            inventory.remove(item, *amount);
        }
        // Tile.getX/getY use drawx/drawy, including the multiblock offset.
        let angle = Angles::angle_between(building.x, building.y, target_x, target_y);
        let configuration = definition.borrow();
        let super::runtime::LogisticsBlock::MassDriver(config) = &*configuration else { unreachable!() };
        let shot = DriverShot {
            data,
            team: building.team,
            block: building.block.clone(),
            source_x: building.x,
            source_y: building.y,
            x: building.x + Angles::trnsx(angle, config.translation),
            y: building.y + Angles::trnsy(angle, config.translation),
            rotation: angle,
            damage: total_used as f32 / 2.0,
            velocity_scale: config.bullet_speed * building.time_scale,
            lifetime_scale: config.bullet_lifetime / building.time_scale,
        };
        drop(configuration);
        context.fire(world, shot)
    }
    /// The receive adapter invokes Bullet.remove immediately after this returns;
    /// the mutable cargo is the Bullet's original data, not a copied manifest.
    pub fn handle_payload(
        &mut self,
        building: &mut Building,
        item_capacity: i32,
        data: &mut DriverBulletData,
        mut receive_effects: impl FnMut(&Building),
    ) {
        let inventory = building.items.as_mut().unwrap();
        let mut total = inventory.total();
        for (id, amount) in data.items.iter_mut().enumerate() {
            let add = (*amount).min(item_capacity * 2 - total);
            inventory.add(id as ContentId, add);
            *amount -= add;
            total += add;
            if total >= item_capacity * 2 {
                break;
            }
        }
        receive_effects(building);
        self.reload_counter = 1.0;
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.link.to_be_bytes())?;
        output.write_all(&self.rotation.to_be_bytes())?;
        output.write_all(&[self.state as u8])
    }
    pub fn read(&mut self, input: &mut impl Read) -> io::Result<()> {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.link = i32::from_be_bytes(bytes);
        input.read_exact(&mut bytes)?;
        self.rotation = f32::from_be_bytes(bytes);
        let mut state = [0];
        input.read_exact(&mut state)?;
        self.state = match state[0] {
            0 => DriverState::Idle,
            1 => DriverState::Accepting,
            2 => DriverState::Shooting,
            ordinal => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Invalid DriverState ordinal {ordinal}"),
                ));
            }
        };
        Ok(())
    }
    pub fn draw(
        &self,
        config: &MassDriver,
        block: &Block,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let base = regions.region(&format!("{}-base", block.name));
        draw.sprite(
            &base.name,
            building.x,
            building.y,
            base.width * base.scale,
            base.height * base.scale,
            0.0,
        );
        draw.z = Layer::TURRET;
        let x = building.x
            + Angles::trnsx(
                self.rotation + 180.0,
                self.reload_counter * config.knockback,
            );
        let y = building.y
            + Angles::trnsy(
                self.rotation + 180.0,
                self.reload_counter * config.knockback,
            );
        let region = regions.region(&block.name);
        Drawf::shadow_region(
            draw,
            &region,
            x - (block.size / 2) as f32,
            y - (block.size / 2) as f32,
            self.rotation - 90.0,
        );
        draw.sprite(
            &region.name,
            x,
            y,
            region.width * region.scale,
            region.height * region.scale,
            self.rotation - 90.0,
        );
    }
    pub fn draw_configure(
        &self,
        config: &MassDriver,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        time: f32,
        draw: &mut DrawList,
    ) {
        let size = world.resolve_block(&building.block).size;
        let sin = Mathf::absin(time, 6.0, 1.0);
        let radius = (size as f32 / 2.0 + 1.0) * crate::world::TILE_SIZE + sin - 2.0;
        Drawf::circles(draw, building.x, building.y, radius, Pal::ACCENT);
        for reference in &self.waiting_shooters {
            let shooter = world.resolve_building_ref(units, reference, None);
            Drawf::circles(draw, shooter.x, shooter.y, radius, Pal::PLACE);
            Drawf::arrow(
                draw,
                shooter.x,
                shooter.y,
                building.x,
                building.y,
                size as f32 * crate::world::TILE_SIZE + sin,
                4.0 + sin,
                Pal::PLACE,
            );
        }
        if self.link_valid(config, world, building.tile) {
            let target = world.build_at(self.link).unwrap();
            Drawf::circles(draw, target.x, target.y, radius, Pal::PLACE);
            Drawf::arrow(
                draw,
                building.x,
                building.y,
                target.x,
                target.y,
                size as f32 * crate::world::TILE_SIZE + sin,
                4.0 + sin,
                Pal::ACCENT,
            );
        }
        Drawf::dash_circle(draw, building.x, building.y, config.range, Pal::ACCENT);
    }
}

fn within(a: &Building, b: &Building, range: f32) -> bool {
    (a.x - b.x).powi(2) + (a.y - b.y).powi(2) <= range * range
}
