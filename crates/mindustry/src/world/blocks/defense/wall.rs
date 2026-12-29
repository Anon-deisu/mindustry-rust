// Source: core/src/mindustry/world/blocks/defense/Wall.java
use super::runtime::{DefenseBlock, DefenseRuntime, DefenseState};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{graphics::Color, math::geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    graphics::draw::{BlendMode, DrawList, RegionSource},
    world::{Block, Building, BuildingRef, Definition, meta::BlockGroup},
};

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
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        if block.size == 2 && block.destroy_sound == "unset" {
            block.destroy_sound = "blockExplodeWall".into();
        }
        if !self.flash_hit {
            block.draw_dynamic = false;
        }
        block.draw_cached = true;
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
    fn set_owner(&mut self, owner: BuildingRef);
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
    fn lightning(
        &mut self,
        definition: &Definition<DefenseBlock>,
        rotation: f32,
    ) -> std::io::Result<()>;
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
            && context.chance(definition.with_wall(|wall| wall.lightning_chance) as f64)
        {
            context.lightning(definition, bullet.rotation() + 180.0)?;
            context.sound(&definition.with_wall(|wall| wall.lightning_sound.clone()));
        }
        if definition.with_wall(|wall| wall.chance_deflect) > 0.0 {
            let (vx, vy) = bullet.velocity();
            if (vx * vx + vy * vy).sqrt() <= 0.1 || !bullet.reflectable() {
                return Ok(true);
            }
            if !context
                .chance((definition.with_wall(|wall| wall.chance_deflect) / bullet.damage()) as f64)
            {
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
            bullet.set_owner(building.object_ref());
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

impl DefenseRuntime {
    pub(super) fn wall_autotiles(&self, building: &Building) -> bool {
        matches!(
            self.states.get(&building.id),
            Some(DefenseState::Wall { .. } | DefenseState::ShieldWall { .. })
        ) && self.blocks[&building.block.object_id()].with_wall(|wall| wall.autotile)
    }

    /// Only updateOtherBits requires a center tile. updateAutotileBits accepts
    /// every occupied tile at the block-size offset, in Geometry.d8 order.
    fn adjacent_walls(world: &World, building: &Building, centers: bool) -> [Option<EntityId>; 8] {
        let size = world.resolve_block(&building.block).size;
        Geometry::D8.map(|direction| {
            let x = building.tile_x() + direction.x * size;
            let y = building.tile_y() + direction.y * size;
            let other = world.build(x, y)?;
            (other.block == building.block
                && other.team == building.team
                && (!centers || (other.tile_x() == x && other.tile_y() == y)))
                .then_some(other.id)
        })
    }

    pub(crate) fn wall_proximity_removed(
        world: &mut World,
        building: &Building,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if !frame.services.headless && world.defense.wall_autotiles(building) {
            for id in Self::adjacent_walls(world, building, true).into_iter().flatten() {
                Self::update_wall_bits(world, frame, id);
            }
        }
    }

    pub(super) fn wall_proximity_added(
        world: &mut World,
        reference: &BuildingRef,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if !frame.services.headless && !world.is_generating()
            && let Some(building) = world.buildings.get(&reference.id())
            && world.defense.wall_autotiles(building)
        {
            for id in Self::adjacent_walls(world, building, true).into_iter().flatten() {
                Self::update_wall_bits(world, frame, id);
            }
        }
    }

    pub(super) fn update_wall_bits(
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
    ) {
        if frame.services.headless {
            return;
        }
        let Some(building) = world.buildings.get(&id) else {
            return;
        };
        if !world.defense.wall_autotiles(building) {
            return;
        }
        let neighbors = Self::adjacent_walls(world, building, false).map(|id| id.is_some());
        let (DefenseState::Wall { bits, .. } | DefenseState::ShieldWall { bits, .. }) =
            world.defense.states.get_mut(&id).unwrap()
        else {
            unreachable!()
        };
        if WallBuild::set_bits(bits, neighbors) {
            frame.recache_building(world, building);
        }
    }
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
        Self::set_bits(&mut self.autotile_bits, neighbors)
    }

    fn set_bits(bits: &mut u8, neighbors: [bool; 8]) -> bool {
        let next = neighbors
            .into_iter()
            .enumerate()
            .fold(0, |bits, (i, same)| bits | ((same as u8) << i));
        std::mem::replace(bits, next) != next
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

    pub fn draw(
        &mut self,
        wall: &Wall,
        block: &Block,
        delta: f32,
        paused: bool,
        draw: &mut DrawList,
    ) {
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
        block: &Block,
        autotile_bits: u8,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        base_draw: impl FnOnce(&Building, &mut DrawList),
    ) {
        if wall.autotile {
            let region = regions.region(&format!(
                "{}-{}",
                block.name,
                super::super::tile_bitmask::VALUES[autotile_bits as usize]
            ));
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
            bullet.set_owner(self.base.object_ref());
            bullet.set_team(self.base.team);
            bullet.advance_time(1.0);
            return Ok(false);
        }
        Ok(true)
    }
}
