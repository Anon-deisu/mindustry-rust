// Source: core/src/mindustry/world/blocks/defense/TargetDummy.java
use super::read_f32;
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
        util::strings,
    },
    content::UnitTypes,
    entities::{Unit, unit_ref::UnitRef},
    game::team::DERELICT,
    graphics::{
        Lod,
        draw::{DrawList, TextureRegion, align},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{Block, Building},
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct TargetDummy {
    pub dps_update_time: i32,
    pub unit_type: ContentId,
    pub pull_scale: f32,
    pub empty_str: String,
}
impl TargetDummy {
    pub const MAX_DUMMY_SIZE: f32 = 30.0;
    pub fn new(block: &mut Block) -> Self {
        let dps_update_time = block.timers;
        block.timers += 1;
        block.update = true;
        block.always_update_in_units = true;
        block.configurable = true;
        block.logic_configurable = true;
        block.under_bullets = true;
        block.targetable = false;
        block.allowed_in_payloads = false;
        block.can_overdrive = false;
        block.save_config = true;
        Self {
            dps_update_time,
            unit_type: UnitTypes::DUMMY,
            pull_scale: 0.33,
            empty_str: "---".into(),
        }
    }
}

pub trait TargetDummyContext {
    fn client(&self) -> bool;
    fn time(&self) -> f32;
    fn unit(&self, reference: &UnitRef) -> &Unit;
    fn unit_mut(&mut self, reference: &UnitRef) -> &mut Unit;
    fn unit_by_id(&self, id: EntityId) -> Option<UnitRef>;
    /// UnitType.create(team), TargetDummyUnit.building(build), set(x,y), rotation=90, add().
    fn spawn_unit(&mut self, unit_type: ContentId, building: &Building)
    -> std::io::Result<UnitRef>;
    fn unit_tether_spawned(&mut self, building: &Building, unit: EntityId) -> std::io::Result<()>;
    fn update_boosting(&mut self, unit: &UnitRef, boosting: bool);
    fn move_unit(&mut self, unit: &UnitRef, dx: f32, dy: f32);
    fn look_at(&mut self, unit: &UnitRef, angle: f32);
    fn spawn_effect(&mut self, building: &Building);
}
pub trait TargetDummyDisplay {
    fn format(&self, key: &str, values: &[String]) -> String;
}

#[derive(Clone, Debug)]
pub struct TargetDummyBuild {
    pub read_unit_id: EntityId,
    pub unit: Option<UnitRef>,
    pub reset_time: f32,
    pub total: f32,
    pub reset: f32,
    pub time: f32,
    pub dummy_size: f32,
    pub dps: f32,
    pub total_display: f32,
    pub time_display: f32,
    pub hits: i32,
    pub hits_display: i32,
    pub boosting: bool,
    pub unit_armor: f32,
    pub unit_team: TeamId,
}
impl Default for TargetDummyBuild {
    fn default() -> Self {
        Self {
            read_unit_id: -1,
            unit: None,
            reset_time: 120.0,
            total: 0.0,
            reset: 120.0,
            time: 0.0,
            dummy_size: 12.0,
            dps: 0.0,
            total_display: 0.0,
            time_display: 0.0,
            hits: 0,
            hits_display: 0,
            boosting: false,
            unit_armor: 0.0,
            unit_team: DERELICT,
        }
    }
}
impl TargetDummyBuild {
    pub fn created(&mut self, building: &Building) {
        if self.unit_team == DERELICT {
            self.unit_team = building.team;
        }
    }
    pub fn can_pickup(&self) -> bool {
        false
    }
    pub fn collide(&self) -> bool {
        false
    }
    pub fn collision(&self) -> bool {
        false
    }
    /// Source damage(float) replaces Building.damage rather than repairing damage afterward.
    pub fn accepts_damage(&self) -> bool {
        false
    }
    pub fn config(&self, team: TeamId) -> [i32; 5] {
        [
            i32::from(self.unit_team != team),
            i32::from(self.boosting),
            self.unit_armor as i32,
            self.reset_time as i32,
            if self.dummy_size.is_nan() {
                0x7fc00000
            } else {
                self.dummy_size.to_bits() as i32
            },
        ]
    }
    pub fn configure_int(&self, team: TeamId, index: usize, value: i32) -> [i32; 5] {
        let mut values = self.config(team);
        values[index] = value;
        values
    }
    pub fn dummy_team(&self, team: TeamId, wave_team: TeamId) -> TeamId {
        if self.unit_team != team {
            team
        } else if team != wave_team {
            wave_team
        } else {
            (team as i32 % 255 + 1) as TeamId
        }
    }
    pub fn configure(&mut self, team: TeamId, wave_team: TeamId, values: &[i32]) {
        if values.len() != 5 {
            return;
        }
        self.unit_team = team;
        if values[0] == 1 {
            self.unit_team = self.dummy_team(team, wave_team);
        }
        self.boosting = values[1] == 1;
        self.unit_armor = values[2].clamp(0, 100_000) as f32;
        self.reset_time = values[3] as f32;
        self.dummy_size =
            f32::from_bits(values[4] as u32).clamp(0.1, TargetDummy::MAX_DUMMY_SIZE * 8.0);
        if !self.dummy_size.is_finite() {
            self.dummy_size = 8.0;
        }
    }
    pub fn dummy_hit(&mut self, damage: f32) {
        self.reset = 0.0;
        self.total += damage;
        self.hits = self.hits.wrapping_add(1);
    }
    pub fn update_tile(
        &mut self,
        building: &mut Building,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl TargetDummyContext,
    ) -> std::io::Result<()> {
        if self.unit.as_ref().is_some_and(|unit| {
            let unit = context.unit(unit);
            unit.dead || !unit.added
        }) {
            self.unit = None;
        }
        if self.read_unit_id != -1 {
            self.unit = context.unit_by_id(self.read_unit_id);
            if self.unit.is_some() || !context.client() {
                self.read_unit_id = -1;
            }
        }
        if self.unit_team == DERELICT {
            self.unit_team = building.team;
        }
        if self.unit.is_none() && !context.client() {
            let unit = context.spawn_unit(
                definition.with_target_dummy(|config| config.unit_type),
                building,
            )?;
            let id = unit.id();
            self.unit = Some(unit);
            context.unit_tether_spawned(building, id)?;
        }
        if let Some(reference) = &self.unit {
            context.update_boosting(reference, self.boosting);
            let unit = context.unit_mut(reference);
            unit.shield_comp.armor = self.unit_armor;
            unit.team = self.unit_team;
            unit.hit_size = self.dummy_size;
            unit.hitbox.hit_size = self.dummy_size;
            let mut impulse = Vec2::new(building.x - unit.x, building.y - unit.y);
            impulse.limit(impulse.len() * definition.with_target_dummy(|config| config.pull_scale));
            unit.vel.add(impulse);
            let remote = unit.is_remote();
            if remote {
                context.move_unit(reference, impulse.x, impulse.y);
            }
            let unit = context.unit(reference);
            if unit.moving() {
                let angle = unit.vel.angle();
                context.look_at(reference, angle);
            }
        }
        self.time += delta;
        self.reset += delta;
        if building.timer(
            definition.with_target_dummy(|config| config.dps_update_time) as usize,
            20.0,
            context.time(),
        ) {
            self.dps = self.total / self.time * 60.0;
            self.total_display = self.total;
            self.time_display = self.time / 60.0;
            self.hits_display = self.hits;
        }
        if self.reset >= self.reset_time {
            self.total = 0.0;
            self.time = 0.0;
            self.dps = 0.0;
            self.hits = 0;
        }
        Ok(())
    }
    pub fn spawned(
        &mut self,
        building: &Building,
        id: EntityId,
        context: &mut impl TargetDummyContext,
    ) {
        context.spawn_effect(building);
        if context.client() {
            self.read_unit_id = id;
        }
    }
    pub fn display_dps(
        &self,
        block: &TargetDummy,
        round: bool,
        display: &impl TargetDummyDisplay,
    ) -> String {
        let value = if self.time > 0.0 {
            if round {
                if self.dps > 0.0 {
                    Mathf::round(self.dps).to_string()
                } else {
                    block.empty_str.clone()
                }
            } else {
                strings::auto_fixed(self.total / self.time * 60.0, 2)
            }
        } else {
            block.empty_str.clone()
        };
        display.format("bar.dps", &[value])
    }
    pub fn display_total(&self, block: &TargetDummy, display: &impl TargetDummyDisplay) -> String {
        let values = if self.time > 0.0 {
            [
                Mathf::round(self.total_display).to_string(),
                strings::auto_fixed(self.time_display, 2),
            ]
        } else {
            [block.empty_str.clone(), block.empty_str.clone()]
        };
        display.format("bar.damagetimetotal", &values)
    }
    pub fn display_hits(&self, block: &TargetDummy, display: &impl TargetDummyDisplay) -> String {
        display.format(
            "bar.hits",
            &[if self.time > 0.0 {
                self.hits_display.to_string()
            } else {
                block.empty_str.clone()
            }],
        )
    }
    pub fn draw_select(&self, building: &Building, team_color: Color, draw: &mut DrawList) {
        Drawf::square(
            draw,
            building.x,
            building.y,
            self.dummy_size / std::f32::consts::SQRT_2 - 1.0,
            0.0,
            team_color,
            Pal::GRAY,
            1.0,
        );
    }
    pub fn draw_overlay(
        &self,
        building: &Building,
        block: &TargetDummy,
        base: &Block,
        unit: Option<&Unit>,
        unit_ground_layer: f32,
        unit_hit_size: f32,
        unit_flying_layer: f32,
        tether: Option<&TextureRegion>,
        tether_end: &TextureRegion,
        team_color: Color,
        lod: &Lod,
        ui_scale: f32,
        display: &impl TargetDummyDisplay,
        draw: &mut DrawList,
    ) {
        if let (Some(tether), Some(unit)) = (tether, unit) {
            let z = if unit.elevation > 0.5 {
                unit_flying_layer - 0.01
            } else {
                unit_ground_layer + (unit_hit_size / 4000.0).clamp(0.0, 0.01)
            };
            draw.z = z - 0.01;
            draw.color = team_color;
            Drawf::laser_edge(
                draw, tether, tether_end, building.x, building.y, unit.x, unit.y, 1.0, lod,
            );
            draw.reset();
        }
        draw.z = Layer::OVERLAY_UI;
        let text = format!(
            "{}\n({})\n{}",
            self.display_dps(block, true, display),
            self.display_total(block, display),
            self.display_hits(block, display)
        );
        Drawf::text(
            draw,
            &text,
            building.x,
            building.y + base.size as f32 / 5.0,
            0.0,
            team_color,
            base.size as f32 / 2.5,
            align::CENTER,
            ui_scale,
        );
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        let mut output = crate::io::data::Writes::new(write);
        output.write_i32(self.unit.as_ref().map_or(-1, UnitRef::id))?;
        output.write_bool(self.boosting)?;
        for value in [self.unit_armor, self.reset_time, self.dummy_size] {
            output.write_f32(value)?;
        }
        output.write_i32(self.unit_team as i32)
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        let mut int = [0; 4];
        read.read_exact(&mut int)?;
        self.read_unit_id = i32::from_be_bytes(int);
        let mut byte = [0];
        read.read_exact(&mut byte)?;
        self.boosting = byte[0] != 0;
        self.unit_armor = read_f32(read)?;
        self.reset_time = read_f32(read)?;
        self.dummy_size = read_f32(read)?;
        read.read_exact(&mut int)?;
        self.unit_team = i32::from_be_bytes(int) as TeamId;
        Ok(())
    }
}
