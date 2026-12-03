// Source: core/src/mindustry/world/blocks/environment/Floor.java
use crate::{
    arc::math::Mathf,
    world::{Block, BlockKind},
    ContentId,
};

#[derive(Clone, Debug)]
pub struct Floor {
    pub block: Block,
    pub edge: String,
    pub speed_multiplier: f32,
    pub drag_multiplier: f32,
    pub damage_taken: f32,
    pub drown_time: f32,
    pub walk_effect: String,
    pub walk_sound: String,
    pub drown_update_effect: String,
    pub walk_sound_volume: f32,
    pub walk_sound_pitch_min: f32,
    pub walk_sound_pitch_max: f32,
    pub status: Option<ContentId>,
    pub status_duration: f32,
    pub liquid_drop: Option<ContentId>,
    pub liquid_multiplier: f32,
    pub is_liquid: bool,
    pub overlay_alpha: f32,
    pub supports_overlay: bool,
    pub supports_being_overlaid: bool,
    pub shallow: bool,
    pub blend_group: ContentId,
    pub ore_default: bool,
    pub ore_scale: f32,
    pub ore_threshold: f32,
    pub wall: ContentId,
    pub decoration: Option<ContentId>,
    pub can_shadow: bool,
    pub force_draw_light: bool,
    pub needs_surface: bool,
    pub allow_core_placement: bool,
    pub wall_ore: bool,
    pub blend_id: i32,
    pub tiling_variants: i32,
    pub autotile: bool,
    pub autotile_mid_variants: i32,
    pub autotile_variants: i32,
    pub draw_edge_in: bool,
    pub draw_edge_out: bool,
}
impl Floor {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        Self::with_variants(id, name, 3)
    }
    pub fn with_variants(id: ContentId, name: impl Into<String>, variants: i32) -> Self {
        let mut block = Block::new(id, name);
        block.kind = BlockKind::Floor;
        block.variants = variants;
        block.placeable_liquid = true;
        block.allow_rectangle_placement = true;
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.obstructs_light = false;
        block.place_effect = "rotateBlock".into();
        Self {
            block,
            edge: "stone".into(),
            speed_multiplier: 1.0,
            drag_multiplier: 1.0,
            damage_taken: 0.0,
            drown_time: 0.0,
            walk_effect: "none".into(),
            walk_sound: "none".into(),
            drown_update_effect: "bubble".into(),
            walk_sound_volume: 0.1,
            walk_sound_pitch_min: 0.8,
            walk_sound_pitch_max: 1.2,
            status: Some(0),
            status_duration: 60.0,
            liquid_drop: None,
            liquid_multiplier: 1.0,
            is_liquid: false,
            overlay_alpha: 0.65,
            supports_overlay: false,
            supports_being_overlaid: true,
            shallow: false,
            blend_group: id,
            ore_default: false,
            ore_scale: 24.0,
            ore_threshold: 0.828,
            wall: 0,
            decoration: Some(0),
            can_shadow: true,
            force_draw_light: false,
            needs_surface: true,
            allow_core_placement: false,
            wall_ore: false,
            blend_id: -1,
            tiling_variants: 0,
            autotile: false,
            autotile_mid_variants: 1,
            autotile_variants: 1,
            draw_edge_in: true,
            draw_edge_out: true,
        }
    }
    pub fn init(&mut self, mut lookup_block: impl FnMut(&str) -> Option<ContentId>) {
        self.blend_id = self.blend_group as i32;
        if self.wall == 0 {
            self.wall = match lookup_block(&format!("{}-wall", self.block.name)) {
                Some(id) => id,
                None => lookup_block(&format!(
                    "{}-wall",
                    self.block.name.replace("darksand", "dune")
                ))
                .unwrap_or(0),
            };
        }
        if self.decoration.is_none() {
            self.decoration = lookup_block(&format!("{}-boulder", self.block.name));
        }
        if self.is_liquid && self.walk_effect == "none" {
            self.walk_effect = "ripple".into();
        }
        if self.is_liquid && self.walk_sound == "none" {
            self.walk_sound = "stepWater".into();
        }
    }
    pub fn has_surface(&self) -> bool {
        !self.is_liquid && !self.block.solid
    }
    pub fn is_deep(&self) -> bool {
        self.drown_time > 0.0
    }
    pub fn damages(&self, status_damage: impl FnOnce(ContentId) -> f32) -> bool {
        self.damage_taken > 0.0
            || self
                .status
                .is_some_and(|status| status_damage(status) > 0.0)
    }
    pub fn variant(&self, x: i32, y: i32, max: i32) -> i32 {
        let position = ((x as i16 as i32) << 16) | ((y as i16 as u16) as i32);
        Mathf::random_seed_i32(position as i64, 0, (max - 1).max(0))
    }
    pub fn real_blend_id(&self, tile_floor: &Floor, overlay: &Floor) -> i32 {
        if tile_floor.is_liquid
            && overlay.block.id != 0
            && overlay.block.kind != BlockKind::OreBlock
        {
            -(overlay.blend_id | (tile_floor.blend_id << 15))
        } else {
            self.blend_id
        }
    }
    pub fn check_autotile_same(&self, other: Option<&Floor>) -> bool {
        other.is_some_and(|floor| floor.blend_group == self.blend_group)
    }
}
