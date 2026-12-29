// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::Block;
use crate::{
    TeamId,
    arc::math::Mathf,
    game::Team,
    graphics::draw::{RegionSource, TextureRegion},
};

impl Block {
    /// Block.load: assigning a scalar after this step does not change the
    /// corresponding array entries. Each clone keeps its atlas identity.
    pub fn load_base_regions(&mut self, regions: &dyn RegionSource) {
        self.region = Some(regions.region(&self.name));
        self.custom_shadow_region = Some(regions.region(&format!("{}-shadow", self.name)));
        let team = regions.region(&format!("{}-team", self.name));
        self.load_team_regions(&team, regions);
        self.team_region = Some(team);
        if self.variants != 0 {
            self.load_variants(regions);
            if self.custom_shadow {
                self.variant_shadow_regions = Some(
                    (1..=self.variants)
                        .map(|i| Some(regions.region(&format!("{}-shadow{i}", self.name))))
                        .collect(),
                );
            }
        }
    }

    /// Floor.load also installs a one-entry array for non-variant floors.
    pub(crate) fn load_variants(&mut self, regions: &(impl RegionSource + ?Sized)) {
        let variants = if self.variants > 0 {
            (1..=self.variants)
                .map(|i| Some(regions.region(&format!("{}{i}", self.name))))
                .collect::<Vec<_>>()
        } else {
            vec![Some(regions.region(&self.name))]
        };
        self.region = variants[0].clone();
        self.variant_regions = Some(variants);
    }

    pub fn team_base_region(&self, regions: &(impl RegionSource + ?Sized)) -> TextureRegion {
        self.team_region
            .clone()
            .unwrap_or_else(|| regions.region(&format!("{}-team", self.name)))
    }

    /// Block.createIcons re-resolves the team array after generating palette textures.
    pub fn load_team_regions(
        &mut self,
        base: &TextureRegion,
        regions: &(impl RegionSource + ?Sized),
    ) {
        self.team_regions = Some(
            Team::all()
                .iter()
                .map(|entry| Some(self.load_team_region(entry, base, regions)))
                .collect(),
        );
    }

    fn load_team_region(
        &self,
        team: &Team,
        base: &TextureRegion,
        regions: &(impl RegionSource + ?Sized),
    ) -> TextureRegion {
        if team.has_palette && regions.is_found(base) {
            let name = format!("{}-team-{}", self.name, team.name);
            if regions.has_region(&name) {
                return regions.region(&name);
            }
        }
        base.clone()
    }

    /// The loose-sprite icon generator can query the block before Block.load.
    /// Once loaded, always return the stored object, including error regions.
    pub fn base_region(&self, regions: &(impl RegionSource + ?Sized)) -> TextureRegion {
        self.region.clone().unwrap_or_else(|| {
            if self.variants == 0 {
                regions.region(&self.name)
            } else {
                regions.region(&format!("{}1", self.name))
            }
        })
    }

    pub fn team_overlay(
        &self,
        team: TeamId,
        regions: &(impl RegionSource + ?Sized),
    ) -> (TextureRegion, TextureRegion) {
        let base = self.team_base_region(regions);
        let overlay = if let Some(entries) = &self.team_regions {
            entries[team as usize].as_ref().unwrap().clone()
        } else {
            self.load_team_region(Team::get(team as i32), &base, regions)
        };
        (base, overlay)
    }

    pub fn variant_region(
        &self,
        seed: i64,
        regions: &(impl RegionSource + ?Sized),
    ) -> TextureRegion {
        if self.variants == 0 || (self.variant_regions.is_none() && self.region.is_some()) {
            self.base_region(regions)
        } else {
            self.seeded_variant(seed, regions)
        }
    }

    pub(crate) fn seeded_variant(
        &self,
        seed: i64,
        regions: &(impl RegionSource + ?Sized),
    ) -> TextureRegion {
        let count = self.variant_count();
        self.variant_at(Mathf::random_seed_int(seed, 0, (count - 1).max(0)), regions)
    }

    pub(crate) fn variant_count(&self) -> i32 {
        self.variant_regions
            .as_ref()
            .map_or(self.variants.max(1), |entries| entries.len() as i32)
    }

    pub(crate) fn variant_at(
        &self,
        index: i32,
        regions: &(impl RegionSource + ?Sized),
    ) -> TextureRegion {
        if let Some(entries) = &self.variant_regions {
            entries[index as usize].as_ref().unwrap().clone()
        } else if self.variants > 0 {
            regions.region(&format!("{}{}", self.name, index + 1))
        } else {
            self.base_region(regions)
        }
    }

    pub fn shadow_region(
        &self,
        seed: i64,
        regions: &(impl RegionSource + ?Sized),
    ) -> TextureRegion {
        if self.variants == 0 {
            self.custom_shadow_region
                .clone()
                .unwrap_or_else(|| regions.region(&format!("{}-shadow", self.name)))
        } else if let Some(entries) = &self.variant_shadow_regions {
            let index = Mathf::random_seed_int(seed, 0, (entries.len() as i32 - 1).max(0));
            entries[index as usize].as_ref().unwrap().clone()
        } else {
            let index = Mathf::random_seed_int(seed, 0, self.variants - 1);
            regions.region(&format!("{}-shadow{}", self.name, index + 1))
        }
    }
}
