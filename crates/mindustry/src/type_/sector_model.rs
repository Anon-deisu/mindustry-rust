// Source: core/src/mindustry/type/Sector.java
use super::{ItemSeq, Planet, SectorId, SectorPreset};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec3, geom::Plane},
        settings::Settings,
    },
    content::{Blocks, ContentRegistry, Liquids},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    game::{GameState, SectorInfo},
    graphics::{
        draw::{RegionSource, TextureRegion},
        g3d::planet_grid::{PlanetGrid, Ptile},
    },
    world::{BlockStore, modules::ItemModule},
};
use std::io;

#[derive(Clone, Debug)]
pub struct SectorRect {
    pub center: Vec3,
    pub top: Vec3,
    pub right: Vec3,
    pub result: Vec3,
    pub radius: f32,
    pub rotation: f32,
}
impl SectorRect {
    pub fn new(radius: f32, center: Vec3, top: Vec3, right: Vec3, rotation: f32) -> Self {
        Self {
            radius,
            center,
            top,
            right,
            rotation,
            result: Vec3::ZERO,
        }
    }
    pub fn project(&mut self, x: f32, y: f32) -> Vec3 {
        self.result = self.center;
        self.result
            .add_scaled(self.right, (x - 0.5) * 2.0)
            .add_scaled(self.top, (y - 0.5) * 2.0);
        self.result
    }
}

#[derive(Clone, Debug)]
pub struct Sector {
    pub key: SectorId,
    pub rect: SectorRect,
    pub plane: Plane,
    pub tile: Ptile,
    pub save: Option<i32>,
    pub preset: Option<ContentId>,
    pub shield_target: Option<SectorId>,
    pub info: SectorInfo,
    pub threat: f32,
    pub generate_enemy_base: bool,
    near: Vec<SectorId>,
}
impl Sector {
    pub const THREATS: [&'static str; 5] = ["low", "medium", "high", "extreme", "eradication"];
    pub fn new(
        planet: ContentId,
        radius: f32,
        tile: Ptile,
        grid: &PlanetGrid,
        item_count: usize,
        core_shard: ContentRef,
    ) -> Self {
        let mut plane = Plane::default();
        let rect = if tile.corners.is_empty() {
            SectorRect::new(1.0, Vec3::ZERO, Vec3::Y, Vec3::X, 0.0)
        } else {
            Self::make_rect(radius, &tile, grid, &mut plane)
        };
        let near = tile
            .tiles
            .iter()
            .map(|&id| SectorId {
                planet,
                id: id as i32,
            })
            .collect();
        Self {
            key: SectorId {
                planet,
                id: tile.id as i32,
            },
            rect,
            plane,
            tile,
            save: None,
            preset: None,
            shield_target: None,
            info: SectorInfo::new(item_count, core_shard),
            threat: 0.0,
            generate_enemy_base: false,
            near,
        }
    }
    /// Java ContentParser creates one empty sector for a planet declaration
    /// whose `sectorSize` is zero.  Keep that real owner entry so a later
    /// SectorPreset can initialize against it without a synthetic registry
    /// object or an out-of-bounds sector lookup.
    pub fn empty(planet: ContentId, item_count: usize, core_shard: ContentRef) -> Self {
        Self {
            key: SectorId { planet, id: 0 },
            rect: SectorRect::new(1.0, Vec3::ZERO, Vec3::Y, Vec3::X, 0.0),
            plane: Plane::default(),
            tile: Ptile::empty(),
            save: None,
            preset: None,
            shield_target: None,
            info: SectorInfo::new(item_count, core_shard),
            threat: 0.0,
            generate_enemy_base: false,
            near: Vec::new(),
        }
    }
    pub fn near(&self) -> &[SectorId] {
        &self.near
    }
    pub fn is_near(&self, other: &Sector) -> bool {
        self.near.contains(&other.key)
    }
    pub fn has_save(&self) -> bool {
        self.save.is_some()
    }
    pub fn has_base(&self, state: &GameState) -> bool {
        self.save.is_some()
            && self.info.has_core
            && !(state.is_game() && state.rules.sector == Some(self.key) && state.game_over)
    }
    pub fn is_being_played(&self, state: &GameState, network_client: bool) -> bool {
        state.is_game()
            && state.rules.sector == Some(self.key)
            && !state.game_over
            && !network_client
    }
    pub fn is_attacked(&self, state: &GameState, network_client: bool) -> bool {
        if self.is_being_played(state, network_client) {
            state.rules.waves || state.rules.attack_mode
        } else {
            self.save.is_some() && (self.info.waves || self.info.attack) && self.info.has_core
        }
    }
    pub fn is_frozen(&self, state: &GameState, network_client: bool) -> bool {
        self.is_attacked(state, network_client) && !self.is_being_played(state, network_client)
    }
    pub fn has_enemy_base(&self, state: &GameState, preset: Option<&SectorPreset>) -> bool {
        ((self.generate_enemy_base && preset.is_none())
            || preset.is_some_and(|preset| preset.capture_wave == 0))
            && (self.save.is_none() || self.info.attack || !self.has_base(state))
    }
    pub fn is_captured(&self, state: &GameState, network_client: bool) -> bool {
        if self.is_being_played(state, network_client) {
            !state.rules.waves && !state.rules.attack_mode
        } else {
            self.save.is_some() && !self.info.waves && !self.info.attack
        }
    }
    pub fn unlocked(&self, state: &GameState, preset: Option<&SectorPreset>) -> bool {
        self.has_base(state) || preset.is_some_and(|preset| preset.always_unlocked)
    }
    pub fn locked(&self, state: &GameState, preset: Option<&SectorPreset>) -> bool {
        !self.unlocked(state, preset)
    }
    pub fn is_shielded(
        &self,
        state: &GameState,
        network_client: bool,
        preset: Option<&SectorPreset>,
        is_captured: impl Fn(SectorId) -> bool,
    ) -> bool {
        preset.is_some_and(|preset| {
            !preset.shield_sectors.is_empty()
                && !self.is_captured(state, network_client)
                && preset
                    .shield_sectors
                    .iter()
                    .any(|sector| !is_captured(*sector))
        })
    }
    pub fn allow_launch_schematics(&self, planet: &Planet, preset: Option<&SectorPreset>) -> bool {
        match preset {
            Some(preset) if preset.override_launch_defaults => preset.allow_launch_schematics,
            _ => planet.allow_launch_schematics,
        }
    }
    pub fn allow_launch_loadout(&self, planet: &Planet, preset: Option<&SectorPreset>) -> bool {
        match preset {
            Some(preset) if preset.override_launch_defaults => preset.allow_launch_loadout,
            _ => planet.allow_launch_loadout,
        }
    }
    pub fn name(&self, planet: &Planet, preset: Option<&SectorPreset>) -> String {
        if self.info.name.is_none() {
            if let Some(preset) = preset {
                if preset.require_unlock || preset.show_hidden {
                    return preset.localized_name.clone();
                }
            }
            if planet.sectors.len() == 1 {
                return planet.localized_name.clone();
            }
        }
        self.info
            .name
            .clone()
            .unwrap_or_else(|| self.id.to_string())
    }
    pub fn icon(
        &self,
        preset: Option<&SectorPreset>,
        atlas: &impl RegionSource,
        unlocked: impl FnOnce(&SectorPreset) -> bool,
        content_icon: impl FnOnce(&ContentValue) -> Option<TextureRegion>,
        large_icon: impl FnOnce(&str) -> TextureRegion,
    ) -> Option<TextureRegion> {
        if let Some(content) = &self.info.content_icon {
            return content_icon(content);
        }
        if let Some(name) = &self.info.icon {
            return Some(large_icon(name));
        }
        let preset = preset?;
        if preset.require_unlock && unlocked(preset) {
            preset.ui_icon.as_ref().filter(|icon| atlas.is_found(icon)).cloned()
        } else {
            None
        }
    }
    pub fn icon_char(&self, emoji: impl FnOnce(&ContentValue) -> String) -> Option<String> {
        if let Some(content) = &self.info.content_icon {
            return Some(emoji(content));
        }
        self.info
            .icon
            .as_deref()
            .map(|name| crate::ui::fonts::iconc_code(name).unwrap_or('\0').to_string())
    }
    pub fn display_threat(
        &self,
        preset: Option<&SectorPreset>,
        localized: impl Fn(&str) -> String,
    ) -> String {
        let mut color = Color::WHITE;
        color.lerp(Color::SCARLET, Mathf::round_step(self.threat, 0.25));
        let threat = if preset.is_some_and(|preset| {
            Mathf::equal(
                preset.difficulty,
                super::SectorDifficulty::UNREASONABLE as f32,
            )
        }) {
            "unreasonable"
        } else {
            Self::THREATS
                [((self.threat / 0.25) as i32).min(Self::THREATS.len() as i32 - 1) as usize]
        };
        format!("[#{color}]{}", localized(&format!("threat.{threat}")))
    }
    pub fn get_light(&self, planet: &Planet, solar_position: Vec3, universe_seconds: f32) -> f32 {
        let mut normal = self.tile.v;
        normal
            .rotate(Vec3::Y, -planet.rotation(universe_seconds))
            .nor();
        let mut light = solar_position;
        light.sub(planet.position).nor();
        (normal.dot(light) + 1.0) / 2.0
    }
    pub fn get_size(&self, planet: &Planet) -> i32 {
        planet.sector_size(self)
    }
    pub fn save_info(
        &self,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        let value = self
            .info
            .to_json(registry, blocks)
            .map_err(io::Error::other)?;
        settings.put_json(&format!("{planet_name}-s-{}-info", self.id), &value)
    }
    pub fn set_name(
        &mut self,
        name: String,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        self.info.name = Some(name);
        self.save_info(planet_name, settings, registry, blocks)
    }
    pub fn load_info(
        &mut self,
        planet_name: &str,
        settings: &Settings,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        self.info = settings.get_json_with(
            &format!("{planet_name}-s-{}-info", self.id),
            |value| SectorInfo::from_json(&value, registry),
            || {
                SectorInfo::new(
                    registry.count(ContentType::Item),
                    registry.block_reference(Blocks::CORE_SHARD),
                )
            },
        );
        let block_water = ContentValue::Block(registry.block_reference(Blocks::WATER));
        if let Some(index) = self
            .info
            .resources
            .iter()
            .position(|content| content == &block_water)
        {
            self.info.resources.remove(index);
            self.info.resources.push(ContentValue::Other(ContentKey {
                content_type: ContentType::Liquid,
                id: Liquids::WATER,
            }));
        }
        Ok(())
    }
    pub fn clear_info(
        &mut self,
        planet_name: &str,
        item_count: usize,
        settings: &mut Settings,
        core_shard: ContentRef,
    ) {
        self.info = SectorInfo::new(item_count, core_shard);
        settings.remove(&format!("{planet_name}-s-{}-info", self.id));
    }
    pub fn add_items(
        &mut self,
        items: &ItemSeq,
        state: &GameState,
        network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        if self.is_being_played(state, network_client) {
            if let Some((storage, cap)) = live_core {
                items.each(|item, amount| {
                    storage.add(item, (cap - storage.get(item)).min(amount));
                });
            }
        } else if self.has_base(state) {
            items.each(|item, amount| {
                self.info.items.add(
                    item,
                    (self.info.storage_capacity - self.info.items.get(item)).min(amount),
                )
            });
            self.info.items.check_negative();
            self.save_info(planet_name, settings, registry, blocks)?;
        }
        Ok(())
    }
    pub fn items(
        &self,
        state: &GameState,
        network_client: bool,
        item_count: usize,
        live_core: Option<&ItemModule>,
    ) -> ItemSeq {
        let mut result = ItemSeq::new(item_count);
        if self.is_being_played(state, network_client) {
            if let Some(storage) = live_core {
                for id in 0..item_count {
                    let amount = storage.get(id as ContentId);
                    if amount != 0 {
                        result.add(id as ContentId, amount);
                    }
                }
            }
        } else {
            result.add_seq(&self.info.items);
        }
        result
    }
    pub fn remove_items(
        &mut self,
        items: &ItemSeq,
        state: &GameState,
        network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        let mut removed = items.copy();
        for stack in items {
            removed.set(stack.item, stack.amount.wrapping_neg());
        }
        self.add_items(
            &removed,
            state,
            network_client,
            live_core,
            planet_name,
            settings,
            registry,
            blocks,
        )
    }
    pub fn remove_item(
        &mut self,
        item: ContentId,
        amount: i32,
        state: &GameState,
        network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        let mut removed = ItemSeq::new(registry.count(ContentType::Item));
        removed.add(item, amount.wrapping_neg());
        self.add_items(
            &removed,
            state,
            network_client,
            live_core,
            planet_name,
            settings,
            registry,
            blocks,
        )
    }
    fn make_rect(radius: f32, tile: &Ptile, grid: &PlanetGrid, plane: &mut Plane) -> SectorRect {
        let corners: Vec<_> = tile
            .corners
            .iter()
            .map(|&id| {
                let mut point = grid.corners[id].v;
                point.set_length(radius);
                point
            })
            .collect();
        let mut center = Vec3::ZERO;
        for &corner in &corners {
            center.add(corner);
        }
        center.scl(1.0 / corners.len() as f32);
        let radius = center.dst(corners[0]) * 0.98;
        plane.set_from_points(corners[0], corners[2], corners[4]);
        let mut top = center;
        top.add_xyz(0.0, 1.0, 0.0);
        top = plane.project(top);
        top.sub(center).set_length(radius);
        let mut right = center;
        right.rotate(Vec3::Y, -4.0);
        right = plane.project(right);
        right.sub(center).set_length(radius);
        let mut first = corners[1];
        first.sub(center);
        SectorRect::new(radius, center, top, right, first.angle(top))
    }
}
impl std::ops::Deref for Sector {
    type Target = SectorId;
    fn deref(&self) -> &SectorId {
        &self.key
    }
}
