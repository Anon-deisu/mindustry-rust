// Source: core/src/mindustry/input/InputHandler.java
// Source: core/src/mindustry/core/Renderer.java
//! Shared handles to the original input cutscene and renderer shake fields.
//! The input handler, logic host and HUD observe this one allocation.
use crate::{
    arc::{events::EventListener, math::{Mathf, Rand, Vec2}},
    core::simulation_events::SimulationEvents,
    game::event_type::ResetEvent,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Debug)]
pub struct LogicCutscene(Rc<CutsceneFields>);

#[derive(Debug)]
struct CutsceneFields {
    active: Cell<bool>,
    hide_hud: Cell<bool>,
    pan: Cell<Vec2>,
    speed: Cell<f32>,
    zoom: Cell<f32>,
    shake_intensity: Cell<f32>,
    shake_time: Cell<f32>,
    shake_reduction: Cell<f32>,
    shake_offset: Cell<Vec2>,
}

impl Default for LogicCutscene {
    fn default() -> Self {
        Self(Rc::new(CutsceneFields {
            active: Cell::new(false),
            hide_hud: Cell::new(false),
            pan: Cell::new(Vec2::ZERO),
            speed: Cell::new(0.1),
            zoom: Cell::new(-1.0),
            shake_intensity: Cell::new(0.0),
            shake_time: Cell::new(0.0),
            shake_reduction: Cell::new(0.0),
            shake_offset: Cell::new(Vec2::ZERO),
        }))
    }
}

impl LogicCutscene {
    pub fn active(&self) -> bool { self.0.active.get() }
    pub fn set_active(&self, active: bool) { self.0.active.set(active); }
    pub fn hide_hud(&self) -> bool { self.0.hide_hud.get() }
    pub fn set_hide_hud(&self, hidden: bool) { self.0.hide_hud.set(hidden); }
    pub fn pan(&self) -> Vec2 { self.0.pan.get() }
    pub fn set_pan(&self, pan: Vec2) { self.0.pan.set(pan); }
    pub fn speed(&self) -> f32 { self.0.speed.get() }
    pub fn set_speed(&self, speed: f32) { self.0.speed.set(speed); }
    pub fn zoom(&self) -> f32 { self.0.zoom.get() }
    pub fn set_zoom(&self, zoom: f32) { self.0.zoom.set(zoom); }

    /// InputHandler.reset: pan, speed and zoom are not reset by this method.
    pub fn reset_input(&self) {
        self.set_active(false);
        self.set_hide_hud(false);
    }

    /// Renderer.shake updates the real renderer fields synchronously.
    pub fn shake(&self, intensity: f32, duration: f32) {
        self.0.shake_intensity.set(Mathf::max(
            self.0.shake_intensity.get(), Mathf::clamp_range(intensity, 0.0, 100.0),
        ));
        self.0.shake_time.set(Mathf::max(self.0.shake_time.get(), duration));
        self.0.shake_reduction.set(self.0.shake_intensity.get() / self.0.shake_time.get());
    }

    pub fn reset_shake(&self) {
        self.0.shake_time.set(0.0);
        self.0.shake_intensity.set(0.0);
        self.0.shake_reduction.set(0.0);
        self.0.shake_offset.set(Vec2::ZERO);
    }

    /// Renderer.update's two original Mathf.random draws occur only while shakeTime > 0.
    /// The offset remains the same renderer field until the world pass restores it.
    pub fn prepare_shake(&self, delta: f32, setting: i32, random: &mut Rand) {
        if self.0.shake_time.get() > 0.0 {
            let intensity = self.0.shake_intensity.get() * (setting as f32 / 4.0) * 0.75;
            let mut offset = Vec2::ZERO;
            offset.set_to_random_direction(random);
            offset.scl(random.random_max(intensity));
            self.0.shake_offset.set(offset);
            self.0.shake_intensity.set(self.0.shake_intensity.get() - self.0.shake_reduction.get() * delta);
            self.0.shake_time.set(self.0.shake_time.get() - delta);
            self.0.shake_intensity.set(Mathf::clamp_range(self.0.shake_intensity.get(), 0.0, 100.0));
        } else {
            self.0.shake_offset.set(Vec2::ZERO);
            self.0.shake_intensity.set(0.0);
        }
    }

    pub fn shake_offset(&self) -> Vec2 { self.0.shake_offset.get() }

    pub fn shake_reset_listener(&self) -> EventListener<SimulationEvents, ResetEvent> {
        let renderer = self.clone();
        EventListener::new(move |_, _, _| {
            renderer.reset_shake();
            Ok(())
        })
    }
}
