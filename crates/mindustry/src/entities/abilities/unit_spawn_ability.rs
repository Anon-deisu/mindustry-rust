// Source: core/src/mindustry/entities/abilities/UnitSpawnAbility.java
use std::cell::Cell;
use super::{AbilityData, AbilityUnit, StatusFieldWorld};
use crate::{
    TeamId,
    ctype::ContentRef,
    arc::math::Angles,
    graphics::{
        draw::{DrawList, TextureRegion},
        drawf::Drawf,
        pal::Pal,
    },
};

pub trait UnitSpawnWorld: StatusFieldWorld {
    fn unit_build_speed(&self, team: TeamId) -> f32;
    fn can_create_unit(&self, team: TeamId, unit_type: &ContentRef) -> bool;
    /// Creates the object on client and server, fires UnitCreateEvent, and only
    /// adds/notifies on the server, in that order, using the shared world RNG.
    fn ability_spawn_unit(
        &mut self,
        owner: &mut Self::Unit,
        unit_type: &ContentRef,
        x: f32,
        y: f32,
    ) -> std::io::Result<()>;
}
#[derive(Clone, Debug)]
pub struct UnitSpawnAbility {
    pub base: AbilityData,
    pub unit: Option<ContentRef>,
    pub spawn_time: f32,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub spawn_effect: String,
    pub parentize_effects: bool,
    pub timer: Cell<f32>,
}
impl Default for UnitSpawnAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            unit: None,
            spawn_time: 60.0,
            spawn_x: 0.0,
            spawn_y: 0.0,
            spawn_effect: "spawn".into(),
            parentize_effects: false,
            timer: Cell::new(0.0),
        }
    }
}
impl UnitSpawnAbility {
    pub fn new(unit: ContentRef, spawn_time: f32, spawn_x: f32, spawn_y: f32) -> Self {
        Self {
            unit: Some(unit),
            spawn_time,
            spawn_x,
            spawn_y,
            ..Self::default()
        }
    }
    pub fn update<W: UnitSpawnWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) -> std::io::Result<()> {
        self.timer.set(self.timer.get() + (delta * world.unit_build_speed(unit.team())));
        if self.timer.get() >= self.spawn_time && world.can_create_unit(unit.team(), self.unit.as_ref().unwrap()) {
            let (ux, uy) = unit.position();
            let x = ux + Angles::trnsx_xy(unit.rotation(), self.spawn_y, -self.spawn_x);
            let y = uy + Angles::trnsy_xy(unit.rotation(), self.spawn_y, -self.spawn_x);
            world.effect(
                unit,
                &self.spawn_effect,
                x,
                y,
                0.0,
                if self.parentize_effects {
                    Some(unit.unit_ref())
                } else {
                    None
                },
            );
            world.ability_spawn_unit(unit, self.unit.as_ref().unwrap(), x, y)?;
            self.timer.set(0.0);
        }
        Ok(())
    }
    pub fn draw(
        &self,
        unit: &impl AbilityUnit,
        can_create: bool,
        draw: &mut DrawList,
        full_icon: &TextureRegion,
    ) {
        if can_create {
            let (ux, uy) = unit.position();
            let x = ux + Angles::trnsx_xy(unit.rotation(), self.spawn_y, -self.spawn_x);
            let y = uy + Angles::trnsy_xy(unit.rotation(), self.spawn_y, -self.spawn_x);
            Drawf::construct(
                draw,
                x,
                y,
                full_icon,
                Pal::ACCENT,
                unit.rotation() - 90.0,
                self.timer.get() / self.spawn_time,
                1.0,
                self.timer.get(),
            );
        }
    }
}
