// Source: core/src/mindustry/entities/Damage.java (applySuppression)
use crate::{TeamId, arc::graphics::Color};

#[derive(Clone, Debug)]
pub enum SuppressionSource {
    None,
    Position(crate::arc::math::Vec2),
    Unit(super::unit_ref::UnitRef),
}

pub struct SuppressionBuilding {
    pub x: f32,
    pub y: f32,
    pub size: i32,
    pub heal_suppression_time: f32,
    pub was_recently_healed: bool,
    pub suppressable: bool,
}

#[derive(Clone)]
pub struct SuppressionTask<B, S> {
    pub building: B,
    pub source: S,
    pub color: Color,
}

/// B and S are retained object references, not position snapshots or network IDs.
pub trait SuppressionContext {
    type Building: Clone;
    type Source: Clone;
    fn nearby_enemy_buildings(
        &self,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
    ) -> Vec<Self::Building>;
    fn building(&self, building: &Self::Building) -> SuppressionBuilding;
    fn time(&self) -> f32;
    fn headless(&self) -> bool;
    fn apply_heal_suppression(&mut self, building: &Self::Building, amount: f32, color: Color);
    fn chance(&mut self, chance: f32) -> bool;
    fn random_max(&mut self, max: f32) -> f32;
    fn random_range(&mut self, range: f32) -> f32;
    fn schedule(&mut self, delay: f32, task: SuppressionTask<Self::Building, Self::Source>);
    fn effect(&mut self, x: f32, y: f32, color: Color, source: Self::Source);
}

pub fn apply_suppression<C: SuppressionContext>(
    context: &mut C,
    team: TeamId,
    x: f32,
    y: f32,
    range: f32,
    reload: f32,
    max_delay: f32,
    apply_particle_chance: f32,
    source: C::Source,
    color: Color,
) {
    let mut builds = Vec::new();
    for building in context.nearby_enemy_buildings(team, x, y, range) {
        let before = context.building(&building);
        context.apply_heal_suppression(&building, reload + 1.0, color);
        if (before.was_recently_healed || before.suppressable)
            && !context.headless()
            && before.heal_suppression_time - context.time() <= reload / 2.0
        {
            builds.push(building);
        }
    }
    let chance = apply_particle_chance / builds.len() as f32;
    for building in builds {
        if context.chance(chance) {
            let delay = context.random_max(max_delay);
            context.schedule(
                delay,
                SuppressionTask {
                    building,
                    source: source.clone(),
                    color,
                },
            );
        }
    }
}

pub fn run_particle<C: SuppressionContext>(
    context: &mut C,
    task: SuppressionTask<C::Building, C::Source>,
) {
    let building = context.building(&task.building);
    let x = building.x + context.random_range(building.size as f32 * 8.0 / 2.0);
    let y = building.y + context.random_range(building.size as f32 * 8.0 / 2.0);
    context.effect(x, y, task.color, task.source);
}
