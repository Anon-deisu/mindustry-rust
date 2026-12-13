// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
use super::{PayloadRef, PayloadBlock, PayloadBlockState};
use crate::{
    EntityId, TilePosition,
    arc::math::{Angles, Interp, Mathf, Vec2},
    core::World,
    ctype::ModOrigin,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{Block, Building, BuildingRef, TILE_SIZE, draw::sprite, meta::BlockGroup},
};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
};

#[derive(Clone, Debug)]
pub struct PayloadMassDriver {
    pub payload: PayloadBlock,
    pub range: f32,
    pub rotate_speed: f32,
    pub length: f32,
    pub knockback: f32,
    pub reload: f32,
    pub charge_time: f32,
    pub max_payload_size: f32,
    pub grab_width: f32,
    pub grab_height: f32,
    pub shoot_effect: String,
    pub smoke_effect: String,
    pub receive_effect: String,
    pub shoot_sound: String,
    pub receive_sound: String,
    pub shoot_sound_volume: f32,
    pub shake: f32,
    pub transfer_effect: String,
}
impl PayloadMassDriver {
    pub fn new(block: &mut Block) -> Self {
        let payload = PayloadBlock::new(block);
        block.update = true;
        block.solid = true;
        block.configurable = true;
        block.has_power = true;
        block.outline_icon = true;
        block.sync = true;
        block.rotate = true;
        block.outputs_payload = true;
        block.group = BlockGroup::Units;
        block.region_rotated1 = 1;
        Self {
            payload,
            range: 100.0,
            rotate_speed: 5.0,
            length: 89.0 / 8.0,
            knockback: 5.0,
            reload: 30.0,
            charge_time: 100.0,
            max_payload_size: 3.0,
            grab_width: 8.0,
            grab_height: 11.0 / 4.0,
            shoot_effect: "shootBig2".into(),
            smoke_effect: "shootPayloadDriver".into(),
            receive_effect: "payloadReceive".into(),
            shoot_sound: "massdriver".into(),
            receive_sound: "massdriverReceive".into(),
            shoot_sound_volume: 0.7,
            shake: 3.0,
            transfer_effect: format!("{}-transfer", block.name),
        }
    }
    pub fn init(&mut self, base: &mut Block) {
        base.clip_size = base.clip_size.max(base.size as f32 * TILE_SIZE + (self.range + 4.0) * 2.0);
    }
    pub fn add_stats(&self, stats: &mut crate::world::meta::Stats) {
        use crate::world::meta::{Stat, StatUnit, StatValue};
        stats.add(
            Stat::PAYLOAD_CAPACITY,
            StatValue::Squared {
                value: self.max_payload_size,
                unit: StatUnit::BLOCKS_SQUARED,
            },
        );
        stats.add_number(
            Stat::RELOAD,
            60.0 / (self.charge_time + self.reload),
            StatUnit::PER_SECOND,
        );
        stats.add_number(Stat::SHOOT_RANGE, self.range / TILE_SIZE, StatUnit::BLOCKS);
    }
    pub fn icons(&self, base: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
        vec![
            self.part(base, "-base", regions),
            self.factory_region(base, "-out", regions),
            self.part(base, "", regions),
        ]
    }
    pub fn regions_to_outline(&self, base: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
        ["-left", "-right", "-cap"]
            .iter()
            .map(|suffix| self.part(base, suffix, regions))
            .collect()
    }
    fn part(&self, base: &Block, suffix: &str, regions: &impl RegionSource) -> TextureRegion {
        regions.region(&format!("{}{suffix}", base.name))
    }
    fn factory_region(&self, base: &Block, suffix: &str, regions: &impl RegionSource) -> TextureRegion {
        let mod_name = match &base.minfo.origin {
            Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
            _ => None,
        };
        self.payload.factory_region(base, suffix, mod_name, regions)
    }
    pub fn draw_plan(
        &self,
        base: &Block,
        x: f32,
        y: f32,
        rotation: i32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        sprite(draw, &self.part(base, "-base", regions), x, y, 0.0);
        sprite(draw, &self.factory_region(base, "-top", regions), x, y, 0.0);
        sprite(
            draw,
            &self.factory_region(base, "-out", regions),
            x,
            y,
            rotation as f32 * 90.0,
        );
        sprite(draw, &self.part(base, "", regions), x, y, 0.0);
    }
    pub fn accept_unit_payload(&self, unit: &crate::entities::comp::unit_comp::Unit) -> bool {
        unit.hit_size <= self.max_payload_size * TILE_SIZE
    }
    pub fn draw_place(
        &self,
        base: &Block,
        x: i32,
        y: i32,
        selected: Option<&Building>,
        time: f32,
        draw: &mut DrawList,
    ) {
        let (x, y) = (x as f32 * TILE_SIZE, y as f32 * TILE_SIZE);
        Drawf::dash_circle(draw, x, y, self.range, Pal::ACCENT);
        if let Some(selected) = selected.filter(|selected| {
            selected.block == base.reference()
                && (selected.x - x).powi(2) + (selected.y - y).powi(2) <= self.range * self.range
        }) {
            let sin = Mathf::absin(time, 6.0, 1.0);
            let mut vector = Vec2::new(
                x + base.offset - selected.x,
                y + base.offset - selected.y,
            );
            vector.limit((base.size as f32 / 2.0 + 1.0) * TILE_SIZE + sin + 0.5);
            let (x1, y1, x2, y2) = (
                selected.x + vector.x,
                selected.y + vector.y,
                x - vector.x,
                y - vector.y,
            );
            let segments =
                (((selected.x - x).powi(2) + (selected.y - y).powi(2)).sqrt() / TILE_SIZE) as i32;
            draw.stroke = 4.0;
            draw.color = Pal::GRAY;
            dashed_line(draw, x1, y1, x2, y2, segments);
            draw.stroke = 2.0;
            draw.color = Pal::PLACING;
            dashed_line(draw, x1, y1, x2, y2, segments);
            draw.reset();
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PayloadDriverState {
    #[default]
    Idle,
    Accepting,
    Shooting,
}

pub struct PayloadDriverStateData {
    pub base: PayloadBlockState,
    pub link: TilePosition,
    pub turret_rotation: f32,
    pub reload_counter: f32,
    pub charge: f32,
    pub target_size: f32,
    pub current_size: f32,
    pub pay_length: f32,
    pub effect_delay_timer: f32,
    pub last_other: Option<BuildingRef>,
    pub rec_payload: Option<PayloadRef>,
    pub loaded: bool,
    pub charging: bool,
    pub state: PayloadDriverState,
    pub waiting_shooters: VecDeque<BuildingRef>,
}
impl PayloadDriverStateData {
    pub const VERSION: u8 = 1;
    pub fn new(block: &PayloadMassDriver) -> Self {
        Self {
            base: PayloadBlockState::default(),
            link: -1,
            turret_rotation: 90.0,
            reload_counter: 0.0,
            charge: 0.0,
            target_size: block.grab_width * 2.0,
            current_size: block.grab_width * 2.0,
            pay_length: 0.0,
            effect_delay_timer: -1.0,
            last_other: None,
            rec_payload: None,
            loaded: false,
            charging: false,
            state: PayloadDriverState::Idle,
            waiting_shooters: VecDeque::new(),
        }
    }
    pub fn current_shooter(&self) -> Option<&BuildingRef> {
        self.waiting_shooters.front()
    }
    pub fn configure_relative(&mut self, building: &Building, x: i32, y: i32) {
        self.link = ((building.tile_x() + x) << 16) | ((building.tile_y() + y) & 0xffff);
    }
    pub fn config(&self, building: &Building) -> (i32, i32) {
        (
            (self.link >> 16) - building.tile_x(),
            (self.link as i16 as i32) - building.tile_y(),
        )
    }
    pub fn accept_payload(
        &self,
        block: &PayloadMassDriver,
        payload: &PayloadRef,
        world: &World,
        units: &crate::entities::UnitWorld,
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        self.base.accept_payload()
            && payload.size_with_detached(world, units, detached, None) <= block.max_payload_size * TILE_SIZE
    }
    pub fn progress(&self, block: &PayloadMassDriver) -> f32 {
        (1.0 - self.reload_counter / block.reload).clamp(0.0, 1.0)
    }
    pub fn build_rotation(&self, building: &Building) -> f32 {
        building.rotation as f32
    }
    pub fn payload_transform(&self, building: &Building) -> Option<(PayloadRef, f32, f32, f32)> {
        self.base.payload.as_ref().map(|payload| {
            let (x, y) = if self.loaded {
                (Angles::trnsx(self.turret_rotation, self.pay_length),
                 Angles::trnsy(self.turret_rotation, self.pay_length))
            } else {
                (self.base.pay_vector.x, self.base.pay_vector.y)
            };
            (payload.clone(), building.x + x, building.y + y, self.base.pay_rotation)
        })
    }
    pub fn link_valid(
        &self,
        world: &World,
        building: &Building,
        block: &PayloadMassDriver,
    ) -> Option<EntityId> {
        let other = world.build_at(self.link)?;
        (self.link != -1
            && other.block == building.block
            && other.team == building.team
            && matches!(
                world.payloads.definitions.get(&other.block.object_id()).map(|definition| definition.borrow()).as_deref(),
                Some(super::PayloadDefinition::Extra(
                    super::extra_runtime::PayloadExtraDefinition::MassDriver(_)
                ))
            )
            && (other.x - building.x).powi(2) + (other.y - building.y).powi(2)
                <= block.range * block.range)
            .then_some(other.id)
    }
    /// Keeps the upstream tileConfig receiver as the only authority that changes the link.
    pub fn configure_tapped(
        &self,
        building: &Building,
        other: &Building,
        other_is_driver: bool,
        block: &PayloadMassDriver,
    ) -> crate::world::blocks::distribution::mass_driver::DriverConfigureTap {
        if building.object_ref() == other.object_ref() {
            let deselect = self.link == -1;
            return crate::world::blocks::distribution::mass_driver::DriverConfigureTap::Configure {
                link: -1,
                deselect,
            };
        }
        if self.link == other.tile {
            crate::world::blocks::distribution::mass_driver::DriverConfigureTap::Configure {
                link: -1,
                deselect: false,
            }
        } else if other_is_driver
            && other.team == building.team
            && (other.x - building.x).powi(2) + (other.y - building.y).powi(2)
                <= block.range * block.range
        {
            crate::world::blocks::distribution::mass_driver::DriverConfigureTap::Configure {
                link: other.tile,
                deselect: false,
            }
        } else {
            crate::world::blocks::distribution::mass_driver::DriverConfigureTap::Continue
        }
    }

    pub fn draw(
        &mut self,
        block: &PayloadMassDriver,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        renderer: &mut impl super::render::PayloadDraw,
    ) {
        let base = world.resolve_block(&building.block);
        let (x, y) = (building.x, building.y);
        let (tx, ty) = (
            x + Angles::trnsx(
                self.turret_rotation + 180.0,
                self.reload_counter * block.knockback,
            ),
            y + Angles::trnsy(
                self.turret_rotation + 180.0,
                self.reload_counter * block.knockback,
            ),
        );
        let rotation = self.turret_rotation - 90.0;
        if renderer.phase() == 0 {
            sprite(draw, &block.part(base, "-base", regions), x, y, 0.0);
            for direction in 0..4 {
                if super::render::blends(world, building, base, direction)
                    && direction != building.rotation
                {
                    sprite(
                        draw,
                        &block.factory_region(base, "-in", regions),
                        x,
                        y,
                        (direction * 90 - 180) as f32,
                    );
                }
            }
            sprite(
                draw,
                &block.factory_region(base, "-out", regions),
                x,
                y,
                building.rotation as f32 * 90.0,
            );
            if let Some((payload, x, y, rotation)) = self.payload_transform(building) {
                renderer.resume_at(1);
                renderer.set_payload(&payload, super::render::PayloadTransform { x, y, rotation }, draw);
                return;
            }
        }
        if renderer.phase() <= 1 {
        if let Some(payload) = self
            .base
            .payload
            .as_ref()
            .filter(|_| self.effect_delay_timer <= 0.0)
        {
            draw.z = if self.loaded {
                Layer::BLOCK_OVER + 0.2
            } else {
                Layer::BLOCK_OVER
            };
            let offset = if self.loaded {
                Vec2::new(
                    Angles::trnsx(self.turret_rotation, self.pay_length),
                    Angles::trnsy(self.turret_rotation, self.pay_length),
                )
            } else {
                self.base.pay_vector
            };
            renderer.resume_at(2);
            renderer.draw_payload(
                payload,
                super::render::PayloadTransform {
                    x: x + offset.x,
                    y: y + offset.y,
                    rotation: self.base.pay_rotation,
                },
                draw,
            );
            return;
        }
        }
        draw.z = Layer::BLOCK_OVER + 0.1;
        sprite(draw, &block.factory_region(base, "-top", regions), x, y, 0.0);
        draw.z = Layer::TURRET;
        Drawf::shadow_region(
            draw,
            &block.part(base, "", regions),
            tx - base.size as f32 / 2.0,
            ty - base.size as f32 / 2.0,
            rotation,
        );
        let side = transformed(
            self.turret_rotation,
            0.0,
            -(self.current_size / 2.0 - block.grab_width),
        );
        let back = transformed(
            self.turret_rotation,
            -(self.current_size / 2.0 - block.grab_height - block.length).max(0.0),
            0.0,
        );
        let (rx, ry) = (tx + side.x + back.x, ty + side.y + back.y);
        let (lx, ly) = (tx - side.x + back.x, ty - side.y + back.y);
        for (suffix, px, py) in [
            ("-cap-outline", tx, ty),
            ("-left-outline", lx, ly),
            ("-right-outline", rx, ry),
            ("-left", lx, ly),
            ("-right", rx, ry),
            ("-cap", tx, ty),
        ] {
            sprite(draw, &block.part(base, suffix, regions), px, py, rotation);
        }
        draw.z = Layer::EFFECT;
        if self.charge > 0.0 {
            if let Some(link) = self.link_valid(world, building, block) {
                let target = &world.buildings[&link];
                let fin = Interp::POW2_OUT.apply(self.charge / block.charge_time);
                let width = self.current_size / 2.0 + 7.0 * (1.0 - fin);
                let right = transformed(self.turret_rotation, block.length * 1.8, width);
                let left = transformed(self.turret_rotation, block.length * 1.8, -width);
                draw.stroke = fin * 1.2;
                draw.color = Pal::ACCENT;
                draw.line(
                    [x + left.x, y + left.y],
                    [target.x - right.x, target.y - right.y],
                );
                draw.line(
                    [x + right.x, y + right.y],
                    [target.x - left.x, target.y - left.y],
                );
                for index in 0..4 {
                    let fraction = 0.5 + (index - 2) as f32 * 0.1;
                    draw.scale = [fin * 1.1, fin * 1.1];
                    sprite(
                        draw,
                        &regions.region("bridge-arrow"),
                        x + (target.x - x) * fraction,
                        y + (target.y - y) * fraction,
                        self.turret_rotation,
                    );
                    draw.scale = [1.0, 1.0];
                }
                draw.reset();
            }
        }
    }

    pub fn draw_configure(
        &self,
        block: &PayloadMassDriver,
        world: &World,
        units: &crate::entities::unit_world::UnitWorld,
        building: &Building,
        time: f32,
        draw: &mut DrawList,
    ) {
        let base = world.resolve_block(&building.block);
        let sin = Mathf::absin(time, 6.0, 1.0);
        let radius = (base.size as f32 / 2.0 + 1.0) * TILE_SIZE + sin - 2.0;
        let arrow_length = base.size as f32 * TILE_SIZE + sin;
        draw.color = Pal::ACCENT;
        draw.stroke = 1.0;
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
                arrow_length,
                4.0 + sin,
                Pal::PLACE,
            );
        }
        if let Some(link) = self.link_valid(world, building, block) {
            let target = &world.buildings[&link];
            Drawf::circles(
                draw,
                target.x,
                target.y,
                (world.resolve_block(&target.block).size as f32 / 2.0 + 1.0) * TILE_SIZE + sin - 2.0,
                Pal::PLACE,
            );
            Drawf::arrow(
                draw,
                building.x,
                building.y,
                target.x,
                target.y,
                arrow_length,
                4.0 + sin,
                Pal::ACCENT,
            );
        }
        Drawf::dash_circle(draw, building.x, building.y, block.range, Pal::ACCENT);
    }

    pub fn write_extra(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.link.to_be_bytes())?;
        output.write_all(&self.turret_rotation.to_be_bytes())?;
        output.write_all(&[self.state as u8])?;
        output.write_all(&self.reload_counter.to_be_bytes())?;
        output.write_all(&self.charge.to_be_bytes())?;
        output.write_all(&[self.loaded as u8, self.charging as u8])
    }
    pub fn read_extra(&mut self, input: &mut dyn Read, revision: u8) -> io::Result<()> {
        let mut number = [0; 4];
        let mut byte = [0];
        input.read_exact(&mut number)?;
        self.link = i32::from_be_bytes(number);
        input.read_exact(&mut number)?;
        self.turret_rotation = f32::from_be_bytes(number);
        input.read_exact(&mut byte)?;
        self.state = match byte[0] {
            0 => PayloadDriverState::Idle,
            1 => PayloadDriverState::Accepting,
            2 => PayloadDriverState::Shooting,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid payload driver state",
                ));
            }
        };
        if revision >= 1 {
            input.read_exact(&mut number)?;
            self.reload_counter = f32::from_be_bytes(number);
            input.read_exact(&mut number)?;
            self.charge = f32::from_be_bytes(number);
            input.read_exact(&mut byte)?;
            self.loaded = byte[0] != 0;
            input.read_exact(&mut byte)?;
            self.charging = byte[0] != 0;
        }
        Ok(())
    }
}

/// Retains the exact Java Payload wrapper throughout transfer effect lifetime.
#[derive(Clone, Debug)]
pub struct PayloadMassDriverData {
    pub x: f32,
    pub y: f32,
    pub ox: f32,
    pub oy: f32,
    pub payload: PayloadRef,
}
impl PayloadMassDriverData {
    pub fn draw(
        &self,
        progress: f32,
        rotation: f32,
        draw: &mut DrawList,
        renderer: &mut impl super::render::PayloadDraw,
    ) {
        let fraction = Interp::SINE_IN.apply(progress);
        let transform = super::render::PayloadTransform {
            x: self.x + (self.ox - self.x) * fraction,
            y: self.y + (self.oy - self.y) * fraction,
            rotation,
        };
        if renderer.phase() == 0 {
            renderer.resume_at(1);
            renderer.set_payload(&self.payload, transform, draw);
            return;
        }
        if renderer.phase() > 1 {
            return;
        }
        renderer.resume_at(2);
        renderer.draw_payload(
            &self.payload,
            super::render::PayloadTransform {
                x: self.x + (self.ox - self.x) * fraction,
                y: self.y + (self.oy - self.y) * fraction,
                rotation,
            },
            draw,
        );
    }
}

#[derive(Clone, Debug)]
pub enum PayloadDriverEvent {
    Sound {
        sound: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    Shake {
        x: f32,
        y: f32,
        intensity: f32,
        duration: f32,
    },
}

fn transformed(rotation: f32, x: f32, y: f32) -> Vec2 {
    let mut vector = Vec2::new(x, y);
    vector.rotate(rotation);
    vector
}

fn dashed_line(draw: &mut DrawList, x: f32, y: f32, x2: f32, y2: f32, segments: i32) {
    for index in (0..segments).step_by(2) {
        let start = index as f32 / segments as f32;
        let end = (index + 1) as f32 / segments as f32;
        draw.line(
            [x + (x2 - x) * start, y + (y2 - y) * start],
            [x + (x2 - x) * end, y + (y2 - y) * end],
        );
    }
}
