// Source: core/src/mindustry/world/blocks/environment/Floor.java
use crate::{
    ContentId,
    arc::math::Mathf,
    ctype::ContentRef,
    graphics::draw::RegionSource,
    world::{Block, BlockKind, TILE_SIZE},
};

#[derive(Debug)]
pub struct Floor {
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
    pub blend_group: ContentRef,
    pub ore_default: bool,
    pub ore_scale: f32,
    pub ore_threshold: f32,
    pub wall: Option<ContentRef>,
    pub decoration: Option<ContentRef>,
    pub can_shadow: bool,
    pub force_draw_light: bool,
    pub needs_surface: bool,
    pub allow_core_placement: bool,
    pub wall_ore: bool,
    pub blend_id: i32,
    pub tiling_variants: i32,
    pub tiling_size: i32,
    pub tile_size_pixels: i32,
    pub autotile: bool,
    pub autotile_mid_variants: i32,
    pub autotile_variants: i32,
    pub draw_edge_in: bool,
    pub draw_edge_out: bool,
}
impl Floor {
    pub fn new(block: &mut Block, air: &ContentRef) -> Self {
        Self::with_variants(block, air, 3)
    }
    pub fn with_variants(block: &mut Block, air: &ContentRef, variants: i32) -> Self {
        block.kind = BlockKind::Floor;
        block.variants = variants;
        block.placeable_liquid = true;
        block.allow_rectangle_placement = true;
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.obstructs_light = false;
        block.place_effect = "rotateBlock".into();
        Self {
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
            blend_group: block.reference(),
            ore_default: false,
            ore_scale: 24.0,
            ore_threshold: 0.828,
            wall: Some(air.clone()),
            decoration: Some(air.clone()),
            can_shadow: true,
            force_draw_light: false,
            needs_surface: true,
            allow_core_placement: false,
            wall_ore: false,
            blend_id: -1,
            tiling_variants: 0,
            tiling_size: 0,
            tile_size_pixels: (TILE_SIZE / 0.25) as i32,
            autotile: false,
            autotile_mid_variants: 1,
            autotile_variants: 1,
            draw_edge_in: true,
            draw_edge_out: true,
        }
    }
    /// Floor.load uses the current atlas scale to split both tiled sprites
    /// and edge sheets. The last variant sets the common grid dimensions.
    pub fn load(&mut self, block: &mut Block, regions: &dyn RegionSource, tile_size_pixels: i32) {
        if self.autotile {
            block.variants = 0;
        }
        block.load_variants(regions);
        self.tile_size_pixels = tile_size_pixels;
        if self.tiling_variants > 0 {
            let last = regions.region(&format!("{}-tile{}", block.name, self.tiling_variants));
            self.tiling_size = last.width as i32 / tile_size_pixels;
            for index in 1..=self.tiling_variants {
                let name = format!("{}-tile{index}", block.name);
                let region = regions.region(&name);
                if region.width as i32 / tile_size_pixels != self.tiling_size
                    || region.height as i32 / tile_size_pixels != self.tiling_size
                {
                    crate::arc::util::log::warn!(
                        "Block: {}: In order to prevent crashes, tiling regions must all be valid regions with the same size. Tiling has been disabled. Sprite '{name}' has a width or height inconsistent with other tiles.",
                        block.name
                    );
                    self.tiling_variants = 0;
                    break;
                }
            }
        }
    }
    pub fn init(
        &mut self,
        block: &Block,
        air: &ContentRef,
        mut lookup_block: impl FnMut(&str) -> Option<ContentRef>,
        mut resolve_id: impl FnMut(&ContentRef) -> ContentId,
    ) {
        self.blend_id = resolve_id(&self.blend_group) as i32;
        if self.wall.as_ref() == Some(air) {
            self.wall = lookup_block(&format!("{}-wall", block.name)).or_else(|| {
                lookup_block(&format!("{}-wall", block.name.replace("darksand", "dune")))
            });
        }
        // Floor.init normalizes an explicitly null or unresolved wall to AIR.
        if self.wall.is_none() {
            self.wall = Some(air.clone());
        }
        if self.decoration.is_none() {
            self.decoration = lookup_block(&format!("{}-boulder", block.name));
        }
        if self.is_liquid && self.walk_effect == "none" {
            self.walk_effect = "ripple".into();
        }
        if self.is_liquid && self.walk_sound == "none" {
            self.walk_sound = "stepWater".into();
        }
    }
    pub fn has_surface(&self, block: &Block) -> bool {
        !self.is_liquid && !block.solid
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
    pub fn real_blend_id(
        &self,
        tile_floor: &Floor,
        overlay: &Floor,
        overlay_block: &Block,
        air: &ContentRef,
    ) -> i32 {
        if tile_floor.is_liquid
            && &overlay_block.reference() != air
            && overlay_block.kind != BlockKind::OreBlock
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
