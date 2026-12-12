// Source: core/src/mindustry/world/blocks/units/RepairTower.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Rect},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{Unit, UnitCombatAccess, unit_ref::UnitRef},
    graphics::Pal,
    world::{Block, Building, meta::BlockFlag},
};

#[derive(Debug)]
pub struct RepairTower {
    pub range: f32,
    pub circle_color: Color,
    pub glow_color: Color,
    pub glow: String,
    pub circle_speed: f32,
    pub circle_stroke: f32,
    pub square_rad: f32,
    pub square_spin_scl: f32,
    pub glow_mag: f32,
    pub glow_scl: f32,
    pub heal_amount: f32,
}
impl RepairTower {
    pub const REFRESH_INTERVAL: f32 = 6.0;
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        block.suppressable = true;
        block.flags = vec![BlockFlag::Repair];
        let mut glow_color = Pal::HEAL;
        glow_color.a = 0.5;
        Self {
            range: 80.0,
            circle_color: Pal::HEAL,
            glow_color,
            glow: format!("{}-glow", block.name),
            circle_speed: 120.0,
            circle_stroke: 3.0,
            square_rad: 3.0,
            square_spin_scl: 0.8,
            glow_mag: 0.5,
            glow_scl: 8.0,
            heal_amount: 1.0,
        }
    }
}

pub struct RepairTowerBuild {
    pub refresh: f32,
    pub warmup: f32,
    pub total_progress: f32,
    pub targets: Vec<UnitRef>,
}
impl RepairTowerBuild {
    pub fn new(random: &mut Rand) -> Self {
        Self {
            refresh: random.random_max(RepairTower::REFRESH_INTERVAL),
            warmup: 0.0,
            total_progress: 0.0,
            targets: Vec::new(),
        }
    }
    pub fn warmup(&self) -> f32 {
        self.warmup
    }
    pub fn should_consume(&self) -> bool {
        !self.targets.is_empty()
    }
    pub fn update_tile(
        &mut self,
        building: &Building,
        world: &mut World,
        units: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
    ) {
        if building.potential_efficiency > 0.0 {
            self.refresh += delta;
            if self.refresh >= RepairTower::REFRESH_INTERVAL {
                self.targets.clear();
                self.refresh = 0.0;
                let definition = world.defense.blocks[&building.block.object_id()].borrow();
                let crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(config) =
                    &*definition
                else {
                    unreachable!()
                };
                let range = config.range;
                drop(definition);
                for target in units.units_in_rect(
                    world,
                    Some(building.team),
                    Rect::new(
                        building.x - range,
                        building.y - range,
                        range * 2.0,
                        range * 2.0,
                    ),
                    detached_unit.as_deref(),
                ) {
                    let unit = units.resolve_ref(world, &target, detached_unit.as_deref());
                    if unit.within(building.x, building.y, range + unit.hit_size / 2.0)
                        && unit.health_comp.damaged()
                    {
                        self.targets.push(target);
                    }
                }
            }
        }
        // Building.checkSuppression creates its effect at this original call point.
        if building.is_heal_suppressed(world.resolve_block(&building.block).suppressable, world.time) {
            let margin = world.resolve_block(&building.block).size as f32 * 8.0 / 2.0 - 1.0;
            if Mathf::chance_delta(&mut world.rng, 0.03, delta) {
                let x = building.x + world.rng.range(margin);
                let y = building.y + world.rng.range(margin);
                frame.emit_position_effect(
                    world,
                    "regenSuppressParticle",
                    x,
                    y,
                    0.0,
                    building.suppress_color,
                );
            }
            self.warmup = 0.0;
            return;
        }
        let mut any = false;
        if building.efficiency > 0.0 {
            for target in &self.targets {
                let definition = world.defense.blocks[&building.block.object_id()].borrow();
                let crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(config) =
                    &*definition
                else {
                    unreachable!()
                };
                let heal_amount = config.heal_amount;
                drop(definition);
                let unit = units.resolve_ref_mut(world, target, detached_unit.as_deref_mut());
                if unit.health_comp.damaged() {
                    unit.heal(heal_amount * building.edelta(delta));
                    any = true;
                }
            }
        }
        self.warmup = Mathf::lerp_delta(
            self.warmup,
            if any { building.efficiency } else { 0.0 },
            0.08,
            delta,
        );
        let definition = world.defense.blocks[&building.block.object_id()].borrow();
        let crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(config) =
            &*definition
        else {
            unreachable!()
        };
        self.total_progress += delta / config.circle_speed;
    }
}
