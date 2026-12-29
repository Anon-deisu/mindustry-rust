// Source: core/src/mindustry/content/Planets.java
use super::Blocks;
use super::{ContentRegistry, DuplicateContentName};
use crate::ContentId;
use crate::ctype::{ContentRef, ContentType};
use crate::{
    arc::graphics::Color,
    ctype::ContentValue,
    graphics::{
        g3d::planet_grid::{PlanetGrid, Ptile},
        pal::Pal,
    },
    type_::{
        Planet, Sector,
        planet::{CloudMeshSpec, PlanetCloudSpec, PlanetGeneratorKind, PlanetMeshSpec},
    },
    world::meta::{Attribute, env},
};

/// Canonical planet and sector objects; renderer/map-generator owners consume their typed factories.
#[derive(Clone, Debug)]
pub struct Planets {
    pub all: Vec<Planet>,
}
impl Planets {
    pub const SUN: ContentId = 0;
    pub const EREKIR: ContentId = 1;
    pub const GIER: ContentId = 2;
    pub const NOTVA: ContentId = 3;
    pub const TANTROS: ContentId = 4;
    pub const SERPULO: ContentId = 5;
    pub const VERILUS: ContentId = 6;
    pub const NAMES: [&'static str; 7] = [
        "sun", "erekir", "gier", "notva", "tantros", "serpulo", "verilus",
    ];
    /// Registers the actual source-order identity table without claiming planet generators are initialized.
    pub fn register_names(registry: &mut ContentRegistry) -> Result<(), DuplicateContentName> {
        for name in Self::NAMES {
            registry.register(ContentType::Planet, name)?;
        }
        Ok(())
    }
    pub fn load(
        registry: &mut ContentRegistry,
        item_count: usize,
    ) -> Result<Self, DuplicateContentName> {
        let mut all = Vec::new();
        let mut sun = Planet::new(
            registry.register(ContentType::Planet, "sun")?,
            "sun",
            None,
            4.0,
            &mut all,
            registry.block_reference(Blocks::CORE_SHARD),
        );
        sun.bloom = true;
        sun.accessible = false;
        sun.mesh_loader = PlanetMeshSpec::Sun {
            divisions: 4,
            octaves: 5.0,
            persistence: 0.3,
            scale: 1.7,
            power: 1.2,
            mag: 1.0,
            color_scale: 1.1,
            colors: [
                0xff7a38ff, 0xff9638ff, 0xffc64cff, 0xffc64cff, 0xffe371ff, 0xf4ee8eff,
            ]
            .into_iter()
            .map(Color::rgba8888)
            .collect(),
        };
        all.push(sun);
        let mut erekir = Planet::new(
            registry.register(ContentType::Planet, "erekir")?,
            "erekir",
            Some(Self::SUN),
            1.0,
            &mut all,
            registry.block_reference(Blocks::CORE_SHARD),
        );
        erekir.set_sector_grid(2, item_count, registry.block_reference(Blocks::CORE_SHARD));
        erekir.generator = Some(PlanetGeneratorKind::Erekir(Default::default()));
        erekir.mesh_loader = PlanetMeshSpec::Hex { divisions: 5 };
        erekir.cloud_mesh_loader = vec![
            PlanetCloudSpec::Sky(CloudMeshSpec {
                seed: 2,
                speed: 0.15,
                radius: 0.14,
                divisions: 5,
                color: Color {
                    a: 0.75,
                    ..Color::rgba8888(0xeba768ff)
                },
                octaves: 2,
                persistence: 0.42,
                scale: 1.0,
                threshold: 0.43,
                transform: crate::graphics::g3d::camera::IDENTITY,
            }),
            PlanetCloudSpec::Sky(CloudMeshSpec {
                seed: 3,
                speed: 0.6,
                radius: 0.15,
                divisions: 5,
                color: Color {
                    a: 0.75,
                    ..Color::rgba8888(0xeea293ff)
                },
                octaves: 2,
                persistence: 0.42,
                scale: 1.2,
                threshold: 0.45,
                transform: crate::graphics::g3d::camera::IDENTITY,
            }),
        ];
        erekir.always_unlocked = true;
        erekir.land_cloud_color = Color::rgba8888(0xed6542ff);
        erekir.atmosphere_color = Color::rgba8888(0xf07218ff);
        erekir.default_env = env::SCORCHING | env::TERRESTRIAL;
        erekir.start_sector = 10;
        erekir.atmosphere_rad_in = 0.02;
        erekir.atmosphere_rad_out = 0.3;
        erekir.tidal_lock = true;
        erekir.orbit_spacing = 2.0;
        erekir.total_radius += 2.6;
        erekir.light_src_to = 0.5;
        erekir.light_dst_from = 0.2;
        erekir.clear_sector_on_lose = true;
        erekir.default_core = registry.block_reference(Blocks::CORE_BASTION);
        erekir.icon_color = Color::rgba8888(0xff9266ff);
        erekir.enemy_build_speed_multiplier = 0.4;
        erekir.allow_launch_to_numbered = false;
        erekir.update_lighting = false;
        erekir.default_attributes.set(Attribute::HEAT, 0.8);
        erekir.rule_setter = crate::type_::planet::RuleSetter(std::sync::Arc::new(|rules, _| {
            rules.wave_team = crate::game::team::MALIS;
            rules.place_range_check = false;
            rules.hide_spawns = false;
            rules.fog = true;
            rules.static_fog = true;
            rules.lighting = false;
            rules.core_destroy_clear = true;
            rules.only_deposit_core = true;
            Ok(())
        }));
        erekir.campaign_rule_defaults.fog = true;
        erekir.campaign_rule_defaults.hide_spawns = false;
        erekir.campaign_rule_defaults.rts_ai = true;
        erekir.unlocked_on_land.push(ContentValue::Block(
            registry.block_reference(Blocks::CORE_BASTION),
        ));
        all.push(erekir);
        let gier_base = registry.block_reference(Blocks::FERRIC_STONE_WALL);
        let gier_tint = registry.block_reference(Blocks::CARBON_WALL);
        let gier = Self::asteroid(
            registry,
            &mut all,
            "gier",
            Self::EREKIR,
            gier_base,
            gier_tint,
            -5,
            0.4,
            7,
            1.0,
            item_count,
            PlanetGeneratorKind::Asteroid {
                base_seed: 0,
                seed: 0,
                min: 25,
                max: 35,
                octaves: 2,
                foct: 3,
                rad_min: 12.0,
                rad_max: 60.0,
                persistence: 0.4,
                scale: 30.0,
                mag: 0.46,
                thresh: 1.0,
                fmag: 0.5,
                fscl: 50.0,
                fper: 0.6,
                stone_chance: 0.0,
                thorium_scl: 1.0,
                copper_scale: 1.0,
                lead_scale: 1.0,
                graphite_scale: 1.0,
                beryllium_scale: 1.0,
                carbon_chance: 0.6,
                ice_chance: 0.0,
                beryl_chance: 0.1,
                ferric_chance: 1.0,
            },
        )?;
        all.push(gier);
        let notva_base = registry.block_reference(Blocks::FERRIC_STONE_WALL);
        let notva_tint = registry.block_reference(Blocks::BERYLLIC_STONE_WALL);
        let notva = Self::asteroid(
            registry,
            &mut all,
            "notva",
            Self::SUN,
            notva_base,
            notva_tint,
            -4,
            0.55,
            9,
            1.3,
            item_count,
            PlanetGeneratorKind::Asteroid {
                base_seed: 0,
                seed: 0,
                min: 20,
                max: 32,
                octaves: 2,
                foct: 3,
                rad_min: 12.0,
                rad_max: 60.0,
                persistence: 0.4,
                scale: 30.0,
                mag: 0.46,
                thresh: 1.0,
                fmag: 0.5,
                fscl: 50.0,
                fper: 0.6,
                stone_chance: 0.0,
                thorium_scl: 1.0,
                copper_scale: 1.0,
                lead_scale: 1.0,
                graphite_scale: 1.0,
                beryllium_scale: 1.0,
                carbon_chance: 0.01,
                ice_chance: 0.0,
                beryl_chance: 0.8,
                ferric_chance: 1.0,
            },
        )?;
        all.push(notva);
        let mut tantros = Planet::new(
            registry.register(ContentType::Planet, "tantros")?,
            "tantros",
            Some(Self::SUN),
            1.0,
            &mut all,
            registry.block_reference(Blocks::CORE_SHARD),
        );
        tantros.set_sector_grid(2, item_count, registry.block_reference(Blocks::CORE_SHARD));
        tantros.generator = Some(PlanetGeneratorKind::Tantros(Default::default()));
        tantros.mesh_loader = PlanetMeshSpec::Hex { divisions: 4 };
        tantros.accessible = false;
        tantros.visible = false;
        tantros.atmosphere_color = Color::rgba8888(0x3db899ff);
        tantros.icon_color = Color::rgba8888(0x597be3ff);
        tantros.start_sector = 10;
        tantros.atmosphere_rad_in = -0.01;
        tantros.atmosphere_rad_out = 0.3;
        tantros.default_env = env::UNDERWATER | env::TERRESTRIAL;
        all.push(tantros);
        let mut serpulo = Planet::new(
            registry.register(ContentType::Planet, "serpulo")?,
            "serpulo",
            Some(Self::SUN),
            1.0,
            &mut all,
            registry.block_reference(Blocks::CORE_SHARD),
        );
        serpulo.set_sector_grid(3, item_count, registry.block_reference(Blocks::CORE_SHARD));
        serpulo.load_planet_data = true;
        serpulo.generator = Some(PlanetGeneratorKind::Serpulo(Default::default()));
        serpulo.mesh_loader = PlanetMeshSpec::Hex { divisions: 6 };
        let mut cloud1 = Pal::SPORE;
        cloud1.mul(0.9);
        cloud1.a = 0.75;
        let mut cloud2 = Color::WHITE;
        cloud2.lerp(Pal::SPORE, 0.55);
        cloud2.a = 0.75;
        serpulo.cloud_mesh_loader = vec![
            PlanetCloudSpec::Sky(CloudMeshSpec {
                seed: 11,
                speed: 0.15,
                radius: 0.13,
                divisions: 5,
                color: cloud1,
                octaves: 2,
                persistence: 0.45,
                scale: 0.9,
                threshold: 0.38,
                transform: crate::graphics::g3d::camera::IDENTITY,
            }),
            PlanetCloudSpec::Sky(CloudMeshSpec {
                seed: 1,
                speed: 0.6,
                radius: 0.16,
                divisions: 5,
                color: cloud2,
                octaves: 2,
                persistence: 0.45,
                scale: 1.0,
                threshold: 0.41,
                transform: crate::graphics::g3d::camera::IDENTITY,
            }),
        ];
        serpulo.enemy_factory_activation_delay = 60.0 * 60.0 * 2.0;
        serpulo.launch_capacity_multiplier = 0.5;
        serpulo.sector_seed = 2;
        serpulo.allow_waves = true;
        serpulo.allow_legacy_launch_pads = true;
        serpulo.allow_sector_invasion = true;
        serpulo.allow_launch_schematics = true;
        serpulo.enemy_core_spawn_replace = true;
        serpulo.allow_launch_loadout = true;
        serpulo.rule_setter = crate::type_::planet::RuleSetter(std::sync::Arc::new(|rules, _| {
            rules.wave_team = crate::game::team::CRUX;
            rules.place_range_check = false;
            rules.hide_spawns = true;
            rules.derelict_repair = true;
            rules.core_destroy_clear = true;
            Ok(())
        }));
        serpulo.show_rts_ai_rule = true;
        serpulo.icon_color = Color::rgba8888(0x7d4dffff);
        serpulo.atmosphere_color = Color::rgba8888(0x3c1b8fff);
        serpulo.atmosphere_rad_in = 0.02;
        serpulo.atmosphere_rad_out = 0.3;
        serpulo.start_sector = 170;
        serpulo.always_unlocked = true;
        serpulo.allow_self_sector_launch = true;
        serpulo.land_cloud_color = Color {
            a: 0.5,
            ..Pal::SPORE
        };
        serpulo.sector_capture_replacements.extend([
            (
                registry.block_reference(Blocks::METAL_TILES12),
                registry.block_reference(Blocks::METAL_TILES11),
            ),
            (
                registry.block_reference(Blocks::METAL_TILES6),
                registry.block_reference(Blocks::METAL_TILES10),
            ),
        ]);
        all.push(serpulo);
        let verilus_base = registry.block_reference(Blocks::STONE_WALL);
        let verilus_tint = registry.block_reference(Blocks::ICE_WALL);
        let verilus = Self::asteroid(
            registry,
            &mut all,
            "verilus",
            Self::SUN,
            verilus_base,
            verilus_tint,
            -1,
            0.5,
            12,
            2.0,
            item_count,
            PlanetGeneratorKind::Asteroid {
                base_seed: 0,
                seed: 0,
                min: 20,
                max: 30,
                octaves: 2,
                foct: 3,
                rad_min: 12.0,
                rad_max: 60.0,
                persistence: 0.4,
                scale: 30.0,
                mag: 0.46,
                thresh: 1.0,
                fmag: 0.5,
                fscl: 50.0,
                fper: 0.6,
                stone_chance: 0.0,
                thorium_scl: 1.0,
                copper_scale: 1.0,
                lead_scale: 1.0,
                graphite_scale: 1.0,
                beryllium_scale: 1.0,
                carbon_chance: 0.1,
                ice_chance: 0.6,
                beryl_chance: 0.0,
                ferric_chance: 0.0,
            },
        )?;
        all.push(verilus);
        Ok(Self { all })
    }
    fn asteroid(
        registry: &mut ContentRegistry,
        all: &mut [Planet],
        name: &str,
        parent: ContentId,
        base: ContentRef,
        tint: ContentRef,
        seed: i32,
        tint_threshold: f32,
        pieces: i32,
        scale: f32,
        item_count: usize,
        generator: PlanetGeneratorKind,
    ) -> Result<Planet, DuplicateContentName> {
        let mut planet = Planet::new(
            registry.register(ContentType::Planet, name)?,
            name,
            Some(parent),
            0.12,
            all,
            registry.block_reference(Blocks::CORE_SHARD),
        );
        planet.has_atmosphere = false;
        planet.update_lighting = false;
        planet.sectors.push(Sector::new(
            planet.id,
            planet.radius,
            Ptile::empty(),
            &PlanetGrid::create(0),
            item_count,
            registry.block_reference(Blocks::CORE_SHARD),
        ));
        planet.cam_radius = 0.68 * scale;
        planet.min_zoom = 0.6;
        planet.draw_orbit = false;
        planet.accessible = false;
        planet.clip_radius = 2.0;
        planet.default_env = env::SPACE;
        planet.icon = "commandRally".into();
        planet.generator = Some(generator);
        planet.mesh_loader = PlanetMeshSpec::Asteroid {
            seed,
            pieces,
            scale,
            tint_threshold,
            base,
            tint,
        };
        Ok(planet)
    }
}
