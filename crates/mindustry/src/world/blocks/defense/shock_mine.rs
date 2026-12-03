// Source: core/src/mindustry/world/blocks/defense/ShockMine.java
use crate::{
    ContentId, TeamId,
    arc::graphics::Color,
    graphics::{
        draw::{DrawList, TextureRegion},
        pal::Pal,
    },
    world::{Block, Building},
};

#[derive(Clone, Debug)]
pub struct ShockMine {
    pub block: Block,
    pub timer_damage: i32,
    pub cooldown: f32,
    pub tile_damage: f32,
    pub damage: f32,
    pub length: i32,
    pub tendrils: i32,
    pub lightning_color: Color,
    pub shots: i32,
    pub inaccuracy: f32,
    pub bullet: Option<ContentId>,
    pub team_alpha: f32,
}
impl ShockMine {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        let timer_damage = block.timers;
        block.timers += 1;
        block.update = false;
        block.destructible = true;
        block.solid = false;
        block.targetable = false;
        Self {
            block,
            timer_damage,
            cooldown: 80.0,
            tile_damage: 5.0,
            damage: 13.0,
            length: 10,
            tendrils: 6,
            lightning_color: Pal::LANCER_LASER,
            shots: 6,
            inaccuracy: 0.0,
            bullet: None,
            team_alpha: 0.3,
        }
    }
}
pub trait ShockMineContext {
    fn time(&self) -> f32;
    fn random(&mut self, maximum: f32) -> f32;
    /// Lightning.create(Bullets.damageLightningGround, ...), not air-hitting default lightning.
    fn ground_lightning(
        &mut self,
        building: &mut Building,
        color: Color,
        damage: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()>;
    fn create_bullet(
        &mut self,
        building: &mut Building,
        bullet: ContentId,
        rotation: f32,
    ) -> std::io::Result<()>;
    fn damage_building(&mut self, building: &mut Building, damage: f32) -> std::io::Result<()>;
}
#[derive(Clone, Debug, Default)]
pub struct ShockMineBuild;
impl ShockMineBuild {
    pub fn unit_on(
        &self,
        building: &mut Building,
        block: &ShockMine,
        unit_team: TeamId,
        context: &mut impl ShockMineContext,
    ) -> std::io::Result<()> {
        if building.enabled
            && unit_team != building.team
            && building.timer(block.timer_damage as usize, block.cooldown, context.time())
        {
            self.triggered(building, block, context)?;
            context.damage_building(building, block.tile_damage)?;
        }
        Ok(())
    }
    pub fn triggered(
        &self,
        building: &mut Building,
        block: &ShockMine,
        context: &mut impl ShockMineContext,
    ) -> std::io::Result<()> {
        for _ in 0..block.tendrils {
            let angle = context.random(360.0);
            context.ground_lightning(
                building,
                block.lightning_color,
                block.damage,
                angle,
                block.length,
            )?;
        }
        if let Some(bullet) = block.bullet {
            for i in 0..block.shots {
                let angle =
                    360.0 / block.shots as f32 * i as f32 + context.random(block.inaccuracy);
                context.create_bullet(building, bullet, angle)?;
            }
        }
        Ok(())
    }
    pub fn draw_team(&self) -> bool {
        false
    }
    pub fn draw_cracks(&self) -> bool {
        false
    }
    pub fn draw_overlay(
        &self,
        building: &Building,
        block: &ShockMine,
        team_region: &TextureRegion,
        mut team_color: Color,
        draw: &mut DrawList,
    ) {
        team_color.a = block.team_alpha;
        draw.color = team_color;
        draw.sprite(
            &team_region.name,
            building.x,
            building.y,
            team_region.width * team_region.scale,
            team_region.height * team_region.scale,
            0.0,
        );
        draw.reset();
    }
}
