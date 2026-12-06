// Source: core/src/mindustry/world/blocks/units/UnitCargoLoader.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    core::World,
    ctype::ContentRef,
    entities::{UnitRef, unit_world::UnitWorld},
    game::GameState,
    graphics::{
        Drawf, Layer, Pal,
        draw::{DrawList, Primitive, RegionSource},
    },
    world::{Block, Building},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct UnitCargoLoader {
    pub unit_type: ContentRef,
    pub unit_build_time: f32,
    pub poly_stroke: f32,
    pub poly_radius: f32,
    pub poly_sides: i32,
    pub poly_rotate_speed: f32,
    pub poly_color: Color,
}
impl UnitCargoLoader {
    pub fn new(block: &mut Block, unit_type: ContentRef) -> Self {
        block.solid = true;
        block.update = true;
        block.has_items = true;
        block.item_capacity = 200;
        block.ambient_sound = "loopUnitBuilding".into();
        Self {
            unit_type,
            unit_build_time: 60.0 * 8.0,
            poly_stroke: 1.8,
            poly_radius: 8.0,
            poly_sides: 6,
            poly_rotate_speed: 1.0,
            poly_color: Pal::ACCENT,
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn can_place_on(&self, units: &UnitWorld, game: &GameState, team: TeamId) -> bool {
        units.can_create_payload_unit_ref(game, team, &self.unit_type)
    }
    pub fn accept_item(&self, base: &Block, building: &Building) -> bool {
        building.items.as_ref().unwrap().total() < base.item_capacity
    }
    pub fn unit_cap_fraction(&self, units: &UnitWorld, game: &GameState, team: TeamId) -> f32 {
        if units.resolve_unit_type(&self.unit_type).use_unit_cap {
            game.teams
                .get(team)
                .map_or(0, |data| data.count_type(self.unit_type.id())) as f32
                / units.unit_payload_cap(game, team) as f32
        } else {
            1.0
        }
    }
}

#[derive(Clone, Debug)]
pub struct UnitTransportSourceBuild {
    pub read_unit_id: EntityId,
    pub build_progress: f32,
    pub total_progress: f32,
    pub warmup: f32,
    pub readiness: f32,
    pub unit: Option<UnitRef>,
}
impl Default for UnitTransportSourceBuild {
    fn default() -> Self {
        Self {
            read_unit_id: -1,
            build_progress: 0.0,
            total_progress: 0.0,
            warmup: 0.0,
            readiness: 0.0,
            unit: None,
        }
    }
}
impl UnitTransportSourceBuild {
    pub fn should_consume(&self) -> bool {
        self.unit.is_none()
    }
    pub fn update_reference(&mut self, world: &World, units: &UnitWorld, network_client: bool, detached_unit: Option<&crate::entities::Unit>) {
        if self.unit.as_ref().is_some_and(|reference| {
            let unit = units.resolve_ref(world, reference, detached_unit);
            unit.dead || !unit.added
        }) {
            self.unit = None;
        }
        if self.read_unit_id != -1 {
            self.unit = if let Some(unit) = detached_unit.filter(|unit| unit.added && unit.id == self.read_unit_id) {
                Some(unit.unit_ref())
            } else {
                units.unit_ref(self.read_unit_id)
            };
            if self.unit.is_some() || !network_client {
                self.read_unit_id = -1;
            }
        }
    }
    pub fn advance(
        &mut self,
        config: &UnitCargoLoader,
        building: &Building,
        can_create: bool,
        delta: f32,
    ) -> bool {
        self.warmup = Mathf::approach(self.warmup, building.efficiency, delta / 60.0);
        self.readiness = Mathf::approach(
            self.readiness,
            if self.unit.is_some() { 1.0 } else { 0.0 },
            delta / 60.0,
        );
        if self.unit.is_none() && can_create {
            self.build_progress += building.edelta(delta) / config.unit_build_time;
            self.total_progress += building.edelta(delta);
            self.build_progress >= 1.0
        } else {
            false
        }
    }
    /// The network caller emits Fx.spawn at the building's current position.
    pub fn spawned(&mut self, id: EntityId, network_client: bool) {
        self.build_progress = 0.0;
        if network_client {
            self.read_unit_id = id;
        }
    }
    pub fn draw(
        &self,
        config: &UnitCargoLoader,
        base: &Block,
        building: &Building,
        units: &UnitWorld,
        regions: &dyn RegionSource,
        time: f32,
        draw: &mut DrawList,
    ) {
        let region = regions.region(&base.name);
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            0.0,
        );
        if self.unit.is_none() {
            draw.z = Layer::BLOCK_OVER;
            let definition = units.resolve_unit_type(&config.unit_type);
            let icon = definition.unlockable.full_icon.as_ref().unwrap();
            Drawf::construct_building(
                draw,
                building,
                icon,
                Pal::ACCENT,
                0.0,
                self.build_progress,
                self.warmup,
                self.total_progress,
                base.size as f32 * crate::world::TILE_SIZE - 4.0,
            );
            draw.z = Layer::BLOCK;
        } else {
            draw.z = Layer::BULLET - 0.01;
            draw.color = config.poly_color;
            let points = (0..config.poly_sides)
                .map(|side| {
                    let angle = time * config.poly_rotate_speed
                        + side as f32 * 360.0 / config.poly_sides as f32;
                    [
                        building.x + Angles::trnsx(angle, config.poly_radius),
                        building.y + Angles::trnsy(angle, config.poly_radius),
                    ]
                })
                .collect();
            draw.push(Primitive::Polyline {
                points,
                stroke: config.poly_stroke * self.readiness,
                closed: true,
            });
            draw.reset();
            draw.z = Layer::BLOCK;
        }
    }
    pub fn write(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.unit.as_ref().map_or(-1, UnitRef::id).to_be_bytes())
    }
    pub fn read(&mut self, input: &mut dyn Read) -> io::Result<()> {
        let mut id = [0; 4];
        input.read_exact(&mut id)?;
        self.read_unit_id = i32::from_be_bytes(id);
        Ok(())
    }
}
