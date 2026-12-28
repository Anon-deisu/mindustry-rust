// Source: core/src/mindustry/world/blocks/defense/ShockwaveTower.java
use crate::{
    ContentId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    entities::entity_pool::EntityHandle,
    graphics::{
        draw::{DrawList, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{Block, Building},
};

#[derive(Debug)]
pub struct ShockwaveTower {
    pub timer_check: i32,
    pub range: f32,
    pub reload: f32,
    pub bullet_damage: f32,
    pub falloff_count: f32,
    pub shake: f32,
    pub check_interval: f32,
    pub shoot_sound: String,
    pub wave_color: Color,
    pub heat_color: Color,
    pub shape_color: Color,
    pub cooldown_multiplier: f32,
    pub hit_effect: String,
    pub wave_effect: String,
    pub shape_rotate_speed: f32,
    pub shape_radius: f32,
    pub shape_sides: i32,
}
impl ShockwaveTower {
    pub fn new(block: &mut Block) -> Self {
        let timer_check = block.timers;
        block.timers += 1;
        block.update = true;
        block.solid = true;
        Self {
            timer_check,
            range: 110.0,
            reload: 90.0,
            bullet_damage: 160.0,
            falloff_count: 20.0,
            shake: 2.0,
            check_interval: 8.0,
            shoot_sound: "shockwaveTower".into(),
            wave_color: Pal::ACCENT,
            heat_color: Pal::TURRET_HEAT,
            shape_color: Color::rgba8888(0xf29c83ff),
            cooldown_multiplier: 1.0,
            hit_effect: "hitSquaresColor".into(),
            wave_effect: "pointShockwave".into(),
            shape_rotate_speed: 1.0,
            shape_radius: 6.0,
            shape_sides: 4,
        }
    }
}
#[derive(Clone, Debug)]
pub struct ShockwaveBullet {
    pub reference: EntityHandle,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub damage: f32,
    pub hittable: bool,
}
pub trait ShockwaveContext {
    fn time(&self) -> f32;
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ShockwaveBullet>;
    fn bullet(&self, reference: &EntityHandle) -> ShockwaveBullet;
    fn set_bullet_damage(&mut self, reference: &EntityHandle, damage: f32);
    fn remove_bullet(
        &mut self,
        reference: &EntityHandle,
        source: &mut Building,
    ) -> std::io::Result<()>;
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, color: Color);
    fn random_range(&mut self, range: f32) -> f32;
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32);
    fn shake(&mut self, building: &Building, amount: f32);
    fn default_team(&self) -> TeamId;
    fn use_trigger(&mut self, source: &mut Building) -> std::io::Result<()>;
}
#[derive(Clone, Debug)]
pub struct ShockwaveTowerBuild {
    pub reload_counter: f32,
    pub heat: f32,
    pub targets: Vec<EntityHandle>,
}
impl ShockwaveTowerBuild {
    pub fn new(block: &ShockwaveTower, random: &mut Rand) -> Self {
        Self {
            reload_counter: random.random_max(block.reload),
            heat: 0.0,
            targets: Vec::new(),
        }
    }
    pub fn should_consume(&self, block: &ShockwaveTower) -> bool {
        self.reload_counter < block.reload
    }
    pub fn progress(&self, block: &ShockwaveTower) -> f32 {
        self.reload_counter / block.reload
    }
    pub fn warmup(&self) -> f32 {
        self.heat
    }
    pub fn update_tile(
        &mut self,
        building: &mut Building,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl ShockwaveContext,
    ) -> std::io::Result<()> {
        if building.potential_efficiency > 0.0 {
            self.reload_counter += building.edelta(delta);
            if self.reload_counter >= definition.with_shockwave(|config| config.reload)
                && building.timer(
                    definition.with_shockwave(|config| config.timer_check) as usize,
                    definition.with_shockwave(|config| config.check_interval),
                    context.time(),
                )
            {
                self.targets.clear();
                for bullet in context.bullets_in_rect(
                    building.x - definition.with_shockwave(|config| config.range),
                    building.y - definition.with_shockwave(|config| config.range),
                    definition.with_shockwave(|config| config.range) * 2.0,
                    definition.with_shockwave(|config| config.range) * 2.0,
                ) {
                    if bullet.team != building.team
                        && bullet.hittable
                        && (bullet.x - building.x).powi(2) + (bullet.y - building.y).powi(2)
                            < (definition.with_shockwave(|config| config.range) + 1.0).powi(2)
                    {
                        self.targets.push(bullet.reference);
                    }
                }
                if !self.targets.is_empty() {
                    self.heat = 1.0;
                    self.reload_counter = 0.0;
                    context.effect(
                        &definition.with_shockwave(|config| config.wave_effect.clone()),
                        building.x,
                        building.y,
                        definition.with_shockwave(|config| config.range),
                        definition.with_shockwave(|config| config.wave_color),
                    );
                    let pitch = 1.0 + context.random_range(0.15);
                    context.sound(
                        &definition.with_shockwave(|config| config.shoot_sound.clone()),
                        building.x,
                        building.y,
                        pitch,
                        1.0,
                    );
                    context.shake(building, definition.with_shockwave(|config| config.shake));
                    let damage = Mathf::min(
                        definition.with_shockwave(|config| config.bullet_damage),
                        definition.with_shockwave(|config| config.bullet_damage)
                            * definition.with_shockwave(|config| config.falloff_count)
                            / self.targets.len() as f32,
                    );
                    for reference in &self.targets {
                        let target = context.bullet(reference);
                        if target.damage > damage {
                            context.set_bullet_damage(reference, target.damage - damage);
                        } else {
                            context.remove_bullet(reference, building)?;
                        }
                        let target = context.bullet(reference);
                        context.effect(
                            &definition.with_shockwave(|config| config.hit_effect.clone()),
                            target.x,
                            target.y,
                            0.0,
                            definition.with_shockwave(|config| config.wave_color),
                        );
                    }
                    if building.team == context.default_team() {
                        context.use_trigger(building)?;
                    }
                }
            }
        }
        self.heat = (self.heat
            - delta / definition.with_shockwave(|config| config.reload)
                * definition.with_shockwave(|config| config.cooldown_multiplier))
        .clamp(0.0, 1.0);
        Ok(())
    }
    pub fn draw_overlay(
        &self,
        building: &Building,
        block: &ShockwaveTower,
        heat_region: &TextureRegion,
        time: f32,
        draw: &mut DrawList,
    ) {
        Drawf::additive(
            draw,
            heat_region,
            block.heat_color,
            self.heat,
            building.x,
            building.y,
            0.0,
            Layer::BLOCK_ADDITIVE,
        );
        draw.z = Layer::EFFECT;
        draw.color = block.shape_color;
        draw.color.lerp(block.wave_color, self.heat.powi(2));
        crate::world::draw::polygon(
            draw,
            building.x,
            building.y,
            block.shape_sides,
            block.shape_radius * building.potential_efficiency,
            time * block.shape_rotate_speed,
            true,
        );
        draw.reset();
    }
    pub fn draw_select(&self, building: &Building, block: &ShockwaveTower, draw: &mut DrawList) {
        Drawf::dash_circle(draw, building.x, building.y, block.range, block.wave_color);
    }
}
