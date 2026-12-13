// Source: core/src/mindustry/world/blocks/defense/Wall.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::graphics::Color,
    graphics::draw::{BlendMode, DrawList, RegionSource, TextureRegion},
    world::{Block, Building, Definition, blocks::tile_bitmask::TileBitmask, meta::BlockGroup},
};
use super::runtime::DefenseBlock;

#[derive(Debug)]
pub struct Wall {
    pub lightning_chance: f32,
    pub lightning_damage: f32,
    pub lightning_length: i32,
    pub lightning_color: Color,
    pub lightning_sound: String,
    pub chance_deflect: f32,
    pub flash_hit: bool,
    pub flash_color: Color,
    pub deflect_sound: String,
    pub autotile: bool,
    pub(crate) pre_init_draw_dynamic: Option<bool>,
    pub(crate) declared_regions: Vec<String>,
    autotile_regions: Option<Box<[TextureRegion; 47]>>,
}

impl Wall {
    pub fn new(block: &mut Block) -> Self {
        block.solid = true;
        block.destructible = true;
        block.group = BlockGroup::Walls;
        block.priority = crate::entities::target_priority::WALL;
        block.build_cost_multiplier = 6.0;
        block.can_overdrive = false;
        block.draw_disabled = false;
        block.crush_damage_multiplier = 5.0;
        block.env_enabled = -1;
        Self {
            lightning_chance: -1.0,
            lightning_damage: 20.0,
            lightning_length: 17,
            lightning_color: Color::rgba8888(0xf3e979ff),
            lightning_sound: "shootArc".into(),
            chance_deflect: -1.0,
            flash_hit: false,
            flash_color: Color::WHITE,
            deflect_sound: "none".into(),
            autotile: false,
            pre_init_draw_dynamic: None,
            declared_regions: Vec::new(),
            autotile_regions: None,
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        if block.is_vanilla() {
            self.pre_init_draw_dynamic = Some(block.draw_dynamic);
        }
        if block.size == 2 && block.destroy_sound == "unset" {
            block.destroy_sound = "blockExplodeWall".into();
        }
        if !self.flash_hit {
            block.draw_dynamic = false;
        }
        block.draw_cached = true;
    }
}

impl Wall {
    pub(super) fn icons(block: &Block, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        vec![if regions.has_region(&block.name) {
            regions.region(&block.name)
        } else {
            regions.region(&format!("{}1", block.name))
        }]
    }
}

impl DefenseBlock {
    // Both the mod atlas pass and a single map content load bind the same fields.
    pub fn load_wall_regions(&mut self, block: &Block, regions: &dyn RegionSource) {
        let wall = match self {
            Self::Wall(wall) => wall,
            Self::ShieldWall(shield) => {
                shield.glow_region = Some(regions.region(&format!("{}-glow", block.name)));
                &mut shield.wall
            }
            _ => unreachable!(),
        };
        for sprite in wall.declared_regions.drain(..) {
            if !regions.is_found(&regions.region(&sprite)) {
                eprintln!("Sprite not found: '{sprite}'");
            }
        }
        if wall.autotile {
            wall.autotile_regions = Some(Box::new(TileBitmask::load(&block.name, |name| {
                regions.region(name)
            })));
        }
    }
}

/// The generated Bullet component supplies these operations; no second Bullet model is stored here.
pub trait WallBullet {
    fn position(&self) -> (f32, f32);
    fn velocity(&self) -> (f32, f32);
    fn rotation(&self) -> f32;
    fn damage(&self) -> f32;
    fn reflectable(&self) -> bool;
    fn set_position(&mut self, x: f32, y: f32);
    fn set_velocity(&mut self, x: f32, y: f32);
    fn set_owner(&mut self, owner: EntityId);
    fn set_team(&mut self, team: TeamId);
    fn advance_time(&mut self, amount: f32);
}

pub trait WallContext {
    fn building_collision(&mut self, building: &mut Building, bullet: &mut dyn WallBullet);
    fn chance(&mut self, probability: f64) -> bool;
    fn lightning(
        &mut self,
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) -> std::io::Result<()>;
    /// Audio consumes the same shared RNG used by Mathf.random(0.9, 1.1).
    fn lightning_sound(&mut self, building: &Building);
    fn deflect_sound(&mut self, building: &Building);
}
pub trait WallPostContext {
    fn building(&self) -> &Building;
    fn hit(&mut self);
    fn chance(&mut self, probability: f64) -> bool;
    fn lightning(&mut self, definition: &Definition<DefenseBlock>, rotation: f32) -> std::io::Result<()>;
    fn sound(&mut self, name: &str);
}
impl Wall {
    /// Wall.collision after the inherited Building.collision has completed synchronously.
    pub fn post_collision(
        definition: &Definition<DefenseBlock>,
        bullet: &mut dyn WallBullet,
        context: &mut impl WallPostContext,
    ) -> std::io::Result<bool> {
        context.hit();
        if definition.with_wall(|wall| wall.lightning_chance) > 0.0
            && context.chance(definition.with_wall(|wall| wall.lightning_chance) as f64) {
            context.lightning(definition, bullet.rotation() + 180.0)?;
            context.sound(&definition.with_wall(|wall| wall.lightning_sound.clone()));
        }
        if definition.with_wall(|wall| wall.chance_deflect) > 0.0 {
            let (vx, vy) = bullet.velocity();
            if (vx * vx + vy * vy).sqrt() <= 0.1 || !bullet.reflectable() {
                return Ok(true);
            }
            if !context.chance((definition.with_wall(|wall| wall.chance_deflect) / bullet.damage()) as f64) {
                return Ok(true);
            }
            context.sound(&definition.with_wall(|wall| wall.deflect_sound.clone()));
            let (bx, by) = bullet.position();
            let (bx, by) = (bx - vx, by - vy);
            bullet.set_position(bx, by);
            let building = context.building();
            if (building.x - bx).abs() > (building.y - by).abs() {
                bullet.set_velocity(-vx, vy);
            } else {
                bullet.set_velocity(vx, -vy);
            }
            bullet.set_owner(building.id);
            bullet.set_team(building.team);
            bullet.advance_time(1.0);
            return Ok(false);
        }
        Ok(true)
    }
}

pub struct WallBuild {
    pub base: Building,
    pub autotile_bits: u8,
    pub hit: f32,
}

impl WallBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base,
            autotile_bits: 0,
            hit: 0.0,
        }
    }

    /// `neighbors` is in Geometry.d8 order and marks identical blocks on the same team.
    /// Returns whether the cached atlas region must be regenerated.
    pub fn update_autotile_bits(&mut self, neighbors: [bool; 8]) -> bool {
        let old = self.autotile_bits;
        self.autotile_bits = neighbors
            .into_iter()
            .enumerate()
            .fold(0, |bits, (i, same)| bits | ((same as u8) << i));
        old != self.autotile_bits
    }

    /// Flash decay occurs during drawing, and deliberately stops while the game is paused.
    pub fn draw_flash_alpha(&mut self, wall: &Wall, delta: f32, paused: bool) -> Option<f32> {
        Self::draw_flash_alpha_fields(&mut self.hit, wall, delta, paused)
    }
    pub fn draw_flash_alpha_fields(
        hit: &mut f32,
        wall: &Wall,
        delta: f32,
        paused: bool,
    ) -> Option<f32> {
        if wall.flash_hit && *hit >= 0.001 {
            let alpha = *hit * 0.5;
            if !paused {
                *hit = (*hit - delta / 10.0).clamp(0.0, 1.0);
            }
            Some(alpha)
        } else {
            None
        }
    }

    pub fn draw(&mut self, wall: &Wall, block: &Block, delta: f32, paused: bool, draw: &mut DrawList) {
        Self::draw_fields(&self.base, wall, block, &mut self.hit, delta, paused, draw);
    }
    pub fn draw_fields(
        building: &Building,
        wall: &Wall,
        block: &Block,
        hit: &mut f32,
        delta: f32,
        paused: bool,
        draw: &mut DrawList,
    ) {
        if let Some(alpha) = Self::draw_flash_alpha_fields(hit, wall, delta, paused) {
            draw.color = wall.flash_color;
            draw.color.a = alpha;
            draw.blend = BlendMode::Additive;
            let size = block.size as f32 * 8.0;
            draw.rect(building.x - size / 2.0, building.y - size / 2.0, size, size);
            draw.blend = BlendMode::Normal;
            draw.reset();
        }
    }
    /// The required base pass is Building.draw (variants and team-top included).
    pub fn draw_cached_fields(
        building: &Building,
        wall: &Wall,
        autotile_bits: u8,
        draw: &mut DrawList,
        base_draw: impl FnOnce(&Building, &mut DrawList),
    ) {
        if wall.autotile {
            let region = &wall.autotile_regions.as_ref().unwrap()[TileBitmask::VALUES[autotile_bits as usize]];
            draw.sprite(
                &region.name,
                building.x,
                building.y,
                region.width * region.scale,
                region.height * region.scale,
                0.0,
            );
        } else {
            base_draw(building, draw);
        }
    }

    /// False prevents the normal Bullet collision/removal path after a reflection.
    pub fn collision(
        &mut self,
        wall: &Wall,
        bullet: &mut dyn WallBullet,
        context: &mut impl WallContext,
    ) -> std::io::Result<bool> {
        context.building_collision(&mut self.base, bullet);
        self.hit = 1.0;
        if wall.lightning_chance > 0.0 && context.chance(wall.lightning_chance as f64) {
            context.lightning(
                self.base.team,
                wall.lightning_color,
                wall.lightning_damage,
                self.base.x,
                self.base.y,
                bullet.rotation() + 180.0,
                wall.lightning_length,
            )?;
            context.lightning_sound(&self.base);
        }
        if wall.chance_deflect > 0.0 {
            let (vx, vy) = bullet.velocity();
            if (vx * vx + vy * vy).sqrt() <= 0.1 || !bullet.reflectable() {
                return Ok(true);
            }
            if !context.chance((wall.chance_deflect / bullet.damage()) as f64) {
                return Ok(true);
            }
            context.deflect_sound(&self.base);
            let (bx, by) = bullet.position();
            let (bx, by) = (bx - vx, by - vy);
            bullet.set_position(bx, by);
            if (self.base.x - bx).abs() > (self.base.y - by).abs() {
                bullet.set_velocity(-vx, vy);
            } else {
                bullet.set_velocity(vx, -vy);
            }
            bullet.set_owner(self.base.id);
            bullet.set_team(self.base.team);
            bullet.advance_time(1.0);
            return Ok(false);
        }
        Ok(true)
    }
}
