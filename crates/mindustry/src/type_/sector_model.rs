// Source: core/src/mindustry/type/Sector.java
use super::{ItemSeq, ItemSeqRef, Planet, SectorId, SectorPreset};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec3, geom::Plane},
        settings::Settings,
    },
    content::{Blocks, ContentRegistry, Liquids},
    ctype::{ContentKey, ContentRef, ContentType, ContentValue},
    game::{GameState, SectorInfo, SectorInfoRef},
    graphics::g3d::planet_grid::{PlanetGrid, Ptile},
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
    pub info: SectorInfoRef,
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
            info: SectorInfoRef::new(SectorInfo::new(item_count, core_shard)),
            threat: 0.0,
            generate_enemy_base: false,
            near,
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
            && self.info.borrow().has_core
            && !(state.is_game() && state.rules.borrow().sector == Some(self.key) && state.game_over)
    }
    pub fn is_being_played(&self, state: &GameState, network_client: bool) -> bool {
        state.is_game()
            && state.rules.borrow().sector == Some(self.key)
            && !state.game_over
            && !network_client
    }
    pub fn is_attacked(&self, state: &GameState, network_client: bool) -> bool {
        if self.is_being_played(state, network_client) {
            state.rules.borrow().waves || state.rules.borrow().attack_mode
        } else {
            self.save.is_some() && (self.info.borrow().waves || self.info.borrow().attack) && self.info.borrow().has_core
        }
    }
    pub fn is_frozen(&self, state: &GameState, network_client: bool) -> bool {
        self.is_attacked(state, network_client) && !self.is_being_played(state, network_client)
    }
    pub fn has_enemy_base(&self, state: &GameState, preset: Option<&SectorPreset>) -> bool {
        ((self.generate_enemy_base && preset.is_none())
            || preset.is_some_and(|preset| preset.capture_wave == 0))
            && (self.save.is_none() || self.info.borrow().attack || !self.has_base(state))
    }
    pub fn is_captured(&self, state: &GameState, network_client: bool) -> bool {
        if self.is_being_played(state, network_client) {
            !state.rules.borrow().waves && !state.rules.borrow().attack_mode
        } else {
            self.save.is_some() && !self.info.borrow().waves && !self.info.borrow().attack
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
        let info = self.info.borrow();
        if info.name.is_none() {
            if let Some(preset) = preset {
                if preset.require_unlock || preset.show_hidden {
                    return preset.localized_name.clone();
                }
            }
            if planet.sectors.len() == 1 {
                return planet.localized_name.clone();
            }
        }
        info
            .name
            .clone()
            .unwrap_or_else(|| self.id.to_string())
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
    pub fn get_size(&self, planet: &Planet) -> i32 { planet.sector_size(self) }
    pub fn save_info(
        &self,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        item_defs: &super::ItemStore,
    ) -> io::Result<()> {
        let value = self.info.borrow().to_json(registry, blocks, item_defs).map_err(io::Error::other)?;
        settings.put_json(&format!("{planet_name}-s-{}-info", self.id), &value)
    }
    pub fn set_name(&mut self, name: String, planet_name: &str, settings: &mut Settings, registry: &ContentRegistry, blocks: &BlockStore, item_defs: &super::ItemStore) -> io::Result<()> {
        self.info.borrow_mut().name = Some(name);
        self.save_info(planet_name, settings, registry, blocks, item_defs)
    }
    pub fn load_info(
        &mut self,
        planet_name: &str,
        settings: &Settings,
        registry: &ContentRegistry,
        item_defs: &super::ItemStore,
    ) -> io::Result<()> {
        self.info = SectorInfoRef::new(settings.get_json_with(
            &format!("{planet_name}-s-{}-info", self.id),
            |value| SectorInfo::from_json(&value, registry, item_defs),
            || SectorInfo::new(registry.count(ContentType::Item), registry.block_reference(Blocks::CORE_SHARD)),
        ));
        let block_water = ContentValue::Block(registry.block_reference(Blocks::WATER));
        let mut info = self.info.borrow_mut();
        if let Some(index) = info
            .resources
            .iter()
            .position(|content| content == &block_water)
        {
            info.resources.remove(index);
            info.resources.push(ContentValue::Liquid(
                registry.liquid_builtin_reference(Liquids::WATER),
            ));
        }
        Ok(())
    }
    pub fn clear_info(&mut self, planet_name: &str, item_count: usize, settings: &mut Settings, core_shard: ContentRef) {
        self.info = SectorInfoRef::new(SectorInfo::new(item_count, core_shard));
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
        item_defs: &super::ItemStore,
    ) -> io::Result<()> {
        self.add_items_slots(items.slot_count(), |id| items.get(id), state,
            network_client, live_core, planet_name, settings, registry, blocks, item_defs)
    }
    /// Java may pass this sector's own retained inventory to addItems. Read
    /// each slot before mutating storage instead of borrowing the argument
    /// ItemSeq for the duration of the transfer.
    pub fn add_items_ref(
        &mut self,
        items: &ItemSeqRef,
        state: &GameState,
        network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        item_defs: &super::ItemStore,
    ) -> io::Result<()> {
        let slot_count = items.borrow().slot_count();
        self.add_items_slots(slot_count, |id| items.borrow().get(id), state,
            network_client, live_core, planet_name, settings, registry, blocks, item_defs)
    }
    fn add_items_slots(
        &mut self,
        slot_count: usize,
        mut amount_at: impl FnMut(ContentId) -> i32,
        state: &GameState,
        network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>,
        planet_name: &str,
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        item_defs: &super::ItemStore,
    ) -> io::Result<()> {
        if self.is_being_played(state, network_client) {
            if let Some((storage, cap)) = live_core {
                for slot in 0..slot_count {
                    let amount = amount_at(slot as ContentId);
                    if amount != 0 {
                        let item = item_defs.current_ref(slot as ContentId);
                        storage.add(&item, (cap - storage.get(&item)).min(amount));
                    }
                }
            }
        } else if self.has_base(state) {
            {
                let info = self.info.borrow();
                for slot in 0..slot_count {
                    let amount = amount_at(slot as ContentId);
                    if amount != 0 {
                        let item = item_defs.current_ref(slot as ContentId);
                        let mut stored = info.items.borrow_mut();
                        let amount = (info.storage_capacity - stored.get(item.id())).min(amount);
                        stored.add(item.id(), amount);
                    }
                }
                info.items.borrow_mut().check_negative();
            }
            self.save_info(planet_name, settings, registry, blocks, item_defs)?;
        }
        Ok(())
    }
    pub fn items(
        &self,
        state: &GameState,
        network_client: bool,
        item_defs: &super::ItemStore,
        live_core: Option<&ItemModule>,
    ) -> ItemSeq {
        let mut result = ItemSeq::new(item_defs.len());
        if self.is_being_played(state, network_client) {
            if let Some(storage) = live_core {
                result.add_module(storage, item_defs);
            }
        } else {
            result.add_seq(&self.info.borrow().items.borrow(), item_defs);
        }
        result
    }
    pub fn remove_items(&mut self, items: &ItemSeq, state: &GameState, network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>, planet_name: &str, settings: &mut Settings, registry: &ContentRegistry, blocks: &BlockStore, item_defs: &super::ItemStore) -> io::Result<()> {
        self.remove_items_copy(items.copy(), state, network_client, live_core, planet_name, settings, registry, blocks, item_defs)
    }
    pub fn remove_items_ref(&mut self, items: &ItemSeqRef, state: &GameState, network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>, planet_name: &str, settings: &mut Settings, registry: &ContentRegistry, blocks: &BlockStore, item_defs: &super::ItemStore) -> io::Result<()> {
        let removed = items.borrow().copy();
        self.remove_items_copy(removed, state, network_client, live_core, planet_name, settings, registry, blocks, item_defs)
    }
    /// Source removeItems explicitly copies once, then negates that copy's
    /// live slots before passing it to addItems.
    fn remove_items_copy(&mut self, mut removed: ItemSeq, state: &GameState, network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>, planet_name: &str, settings: &mut Settings, registry: &ContentRegistry, blocks: &BlockStore, item_defs: &super::ItemStore) -> io::Result<()> {
        for slot in 0..removed.slot_count() {
            let amount = removed.get(slot as ContentId);
            if amount != 0 {
                let item = item_defs.current_ref(slot as ContentId);
                removed.set(item.id(), amount.wrapping_neg());
            }
        }
        self.add_items(&removed, state, network_client, live_core, planet_name, settings, registry, blocks, item_defs)
    }
    pub fn remove_item(&mut self, item: &ContentRef, amount: i32, state: &GameState, network_client: bool,
        live_core: Option<(&mut ItemModule, i32)>, planet_name: &str, settings: &mut Settings, registry: &ContentRegistry, blocks: &BlockStore, item_defs: &super::ItemStore) -> io::Result<()> {
        let mut removed = ItemSeq::new(registry.count(ContentType::Item));
        removed.add(item_defs.resolve(item).id(), amount.wrapping_neg());
        self.add_items(&removed, state, network_client, live_core, planet_name, settings, registry, blocks, item_defs)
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
