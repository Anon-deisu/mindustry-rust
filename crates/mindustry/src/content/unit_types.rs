// Source: core/src/mindustry/content/UnitTypes.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    entities::{
        abilities::{Ability, RepairFieldAbility, ForceFieldAbility, ShieldRegenFieldAbility},
        bullet::{
            BasicBulletType, BombBulletType, BulletType, LaserBoltBulletType, MissileBulletType, ArtilleryBulletType,
        },
        combat_world::CombatWorld,
        pattern::{Pattern, ShootPattern, ShootSpread},
    },
    graphics::Pal,
    type_::{
        ControllerFactory, ControllerSelection, UnitEngine, UnitEntityKind, UnitType, Weapon,
        unit::{ErekirUnitType, TankUnitType, NeoplasmUnitType},
    },
    world::{
        TILE_SIZE,
        meta::{BlockFlag, env},
    },
};

/// Source-order identities, including the three nested missile unit definitions.
pub struct UnitTypes {
    pub all: Vec<UnitType>,
}
impl UnitTypes {
    pub const DAGGER: ContentId = 0;
    pub const MACE: ContentId = 1;
    pub const FORTRESS: ContentId = 2;
    pub const SCEPTER: ContentId = 3;
    pub const REIGN: ContentId = 4;
    pub const NOVA: ContentId = 5;
    pub const PULSAR: ContentId = 6;
    pub const QUASAR: ContentId = 7;
    pub const VELA: ContentId = 8;
    pub const CORVUS: ContentId = 9;
    pub const CRAWLER: ContentId = 10;
    pub const ATRAX: ContentId = 11;
    pub const SPIROCT: ContentId = 12;
    pub const ARKYID: ContentId = 13;
    pub const TOXOPID: ContentId = 14;
    pub const FLARE: ContentId = 15;
    pub const HORIZON: ContentId = 16;
    pub const ZENITH: ContentId = 17;
    pub const ANTUMBRA: ContentId = 18;
    pub const ECLIPSE: ContentId = 19;
    pub const MONO: ContentId = 20;
    pub const POLY: ContentId = 21;
    pub const MEGA: ContentId = 22;
    pub const QUAD: ContentId = 23;
    pub const OCT: ContentId = 24;
    pub const RISSO: ContentId = 25;
    pub const MINKE: ContentId = 26;
    pub const BRYDE: ContentId = 27;
    pub const SEI: ContentId = 28;
    pub const OMURA: ContentId = 29;
    pub const RETUSA: ContentId = 30;
    pub const OXYNOE: ContentId = 31;
    pub const CYERCE: ContentId = 32;
    pub const AEGIRES: ContentId = 33;
    pub const NAVANAX: ContentId = 34;
    pub const ALPHA: ContentId = 35;
    pub const BETA: ContentId = 36;
    pub const GAMMA: ContentId = 37;
    pub const STELL: ContentId = 38;
    pub const LOCUS: ContentId = 39;
    pub const PRECEPT: ContentId = 40;
    pub const VANQUISH: ContentId = 41;
    pub const CONQUER: ContentId = 42;
    pub const MERUI: ContentId = 43;
    pub const CLEROI: ContentId = 44;
    pub const ANTHICUS: ContentId = 45;
    pub const ANTHICUS_MISSILE: ContentId = 46;
    pub const TECTA: ContentId = 47;
    pub const COLLARIS: ContentId = 48;
    pub const ELUDE: ContentId = 49;
    pub const AVERT: ContentId = 50;
    pub const OBVIATE: ContentId = 51;
    pub const QUELL: ContentId = 52;
    pub const QUELL_MISSILE: ContentId = 53;
    pub const DISRUPT: ContentId = 54;
    pub const DISRUPT_MISSILE: ContentId = 55;
    pub const RENALE: ContentId = 56;
    pub const LATUM: ContentId = 57;
    pub const EVOKE: ContentId = 58;
    pub const INCITE: ContentId = 59;
    pub const EMANATE: ContentId = 60;
    pub const BLOCK: ContentId = 61;
    pub const MANIFOLD: ContentId = 62;
    pub const ASSEMBLY_DRONE: ContentId = 63;
    pub const DUMMY: ContentId = 64;
    pub const NAMES: [&'static str; 65] = [
        "dagger",
        "mace",
        "fortress",
        "scepter",
        "reign",
        "nova",
        "pulsar",
        "quasar",
        "vela",
        "corvus",
        "crawler",
        "atrax",
        "spiroct",
        "arkyid",
        "toxopid",
        "flare",
        "horizon",
        "zenith",
        "antumbra",
        "eclipse",
        "mono",
        "poly",
        "mega",
        "quad",
        "oct",
        "risso",
        "minke",
        "bryde",
        "sei",
        "omura",
        "retusa",
        "oxynoe",
        "cyerce",
        "aegires",
        "navanax",
        "alpha",
        "beta",
        "gamma",
        "stell",
        "locus",
        "precept",
        "vanquish",
        "conquer",
        "merui",
        "cleroi",
        "anthicus",
        "anthicus-missile",
        "tecta",
        "collaris",
        "elude",
        "avert",
        "obviate",
        "quell",
        "quell-missile",
        "disrupt",
        "disrupt-missile",
        "renale",
        "latum",
        "evoke",
        "incite",
        "emanate",
        "block",
        "manifold",
        "assembly-drone",
        "dummy",
    ];
    /// Identity registration is separate from initialization of unit gameplay definitions.
    pub fn register_names(registry: &mut ContentRegistry) -> Result<(), DuplicateContentName> {
        for name in Self::NAMES {
            registry.register(ContentType::Unit, name)?;
        }
        Ok(())
    }

    /// Only source-complete constructors enter the live registry; fixed IDs remain sparse.
    /// Initialization (including mirrored weapons) runs exactly once here.
    pub fn load(registry: &ContentRegistry, combat: &mut CombatWorld) -> Self {
        let mut all = vec![
            Self::dagger(combat),
            Self::mace(registry, combat),
            Self::fortress(combat),
            Self::reign(combat),
            Self::nova(combat),
            Self::crawler(combat),
            Self::flare(combat),
            Self::horizon(registry, combat),
            Self::zenith(combat),
            Self::antumbra(registry, combat),
            Self::mono(registry),
            Self::poly(registry, combat),
            Self::mega(registry, combat),
            Self::quad(combat),
            Self::oct(),
            Self::risso(combat),
            Self::bryde(registry, combat),
            Self::alpha(combat),
            Self::beta(combat),
            Self::gamma(combat),
            Self::stell(combat),
            Self::precept(registry, combat),
            Self::vanquish(registry, combat),
            Self::renale(),
            Self::block(),
            Self::manifold(),
            Self::assembly_drone(),
        ];
        for unit in &mut all {
            unit.init_gameplay(&combat.bullet_types);
        }
        Self { all }
    }

    fn dagger(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::DAGGER, "dagger");
        unit.constructor = UnitEntityKind::Mech;
        unit.research_cost_multiplier = 0.5;
        unit.speed = 0.5;
        unit.hit_size = 8.0;
        unit.health = 150.0;
        unit.step_sound_volume = 0.4;
        let mut bullet = BasicBulletType::new(2.5, 9.0);
        bullet.width = 7.0;
        bullet.height = 9.0;
        bullet.base.lifetime = 60.0;
        let mut weapon = Weapon::new("large-weapon");
        weapon.reload = 13.0;
        weapon.x = 4.0;
        weapon.y = 2.0;
        weapon.top = false;
        weapon.eject_effect = "casing1".into();
        weapon.bullet = combat.register_basic(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn mace(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::MACE, "mace");
        unit.constructor = UnitEntityKind::Mech;
        unit.speed = 0.5;
        unit.hit_size = 10.0;
        unit.health = 550.0;
        unit.armor = 4.0;
        let burning = registry
            .id(ContentType::Status, "burning")
            .expect("status effects load before units");
        unit.immunities.insert(burning);
        let mut weapon = Weapon::new("flamethrower");
        weapon.top = false;
        weapon.shoot_sound = "shootFlame".into();
        weapon.shoot_y = 2.0;
        weapon.reload = 22.0;
        weapon.recoil = 1.0;
        weapon.eject_effect = "none".into();
        let mut bullet = BulletType::new(4.2, 37.0 * 2.0);
        bullet.ammo_multiplier = 3.0;
        bullet.hit_size = 7.0;
        bullet.lifetime = 13.0;
        bullet.pierce = true;
        bullet.pierce_building = true;
        bullet.pierce_cap = 2;
        bullet.status_duration = 60.0 * 5.0;
        bullet.shoot_effect = "shootSmallFlame".into();
        bullet.hit_effect = "hitFlameSmall".into();
        bullet.despawn_effect = "none".into();
        bullet.status = burning;
        bullet.keep_velocity = false;
        bullet.hittable = false;
        weapon.bullet = combat.register_type(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn flare(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::FLARE, "flare");
        unit.constructor = UnitEntityKind::Unit;
        unit.research_cost_multiplier = 0.5;
        unit.speed = 2.7;
        unit.accel = 0.08;
        unit.drag = 0.04;
        unit.flying = true;
        unit.health = 70.0;
        unit.engine_offset = 5.75;
        unit.target_flags = vec![Some(BlockFlag::Generator), None];
        unit.hit_size = 9.0;
        unit.item_capacity = 10;
        unit.circle_target = true;
        unit.omni_movement = false;
        unit.rotate_speed = 5.0;
        unit.circle_target_radius = 60.0;
        unit.wreck_sound_volume = 0.7;
        unit.move_sound = "loopThruster".into();
        unit.move_sound_pitch_min = 0.3;
        unit.move_sound_pitch_max = 1.5;
        unit.move_sound_volume = 0.2;
        let mut weapon = Weapon::new("");
        weapon.y = 1.0;
        weapon.x = 0.0;
        weapon.min_shoot_velocity = 2.0;
        weapon.shoot_cone = 10.0;
        weapon.reload = 80.0;
        weapon.shoot = Pattern::Single(ShootPattern {
            shots: 3,
            shot_delay: 3.0,
            ..ShootPattern::default()
        });
        weapon.eject_effect = "casing1".into();
        weapon.mirror = false;
        let mut bullet = BasicBulletType::new(2.5, 9.0);
        bullet.base.inaccuracy = 4.0;
        bullet.width = 7.0;
        bullet.height = 9.0;
        bullet.base.lifetime = 32.0;
        bullet.base.shoot_effect = "shootSmall".into();
        bullet.base.smoke_effect = "shootSmallSmoke".into();
        bullet.base.ammo_multiplier = 2.0;
        weapon.bullet = combat.register_basic(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn mono(registry: &ContentRegistry) -> UnitType {
        let mut unit = UnitType::new(Self::MONO, "mono");
        unit.constructor = UnitEntityKind::Unit;
        unit.default_command = Some(
            registry
                .id(ContentType::UnitCommand, "mine")
                .expect("unit commands load before units"),
        );
        unit.flying = true;
        unit.drag = 0.06;
        unit.accel = 0.12;
        unit.speed = 1.5;
        unit.health = 100.0;
        unit.engine_size = 1.8;
        unit.engine_offset = 5.7;
        unit.range = 50.0;
        unit.is_enemy = false;
        unit.control_select_global = false;
        unit.wreck_sound_volume = 0.7;
        unit.death_sound_volume = 0.7;
        unit.mine_tier = 1;
        unit.mine_speed = 2.5;
        unit
    }

    fn horizon(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::HORIZON, "horizon");
        unit.constructor = UnitEntityKind::Unit;
        unit.health = 340.0;
        unit.speed = 1.65;
        unit.accel = 0.08;
        unit.drag = 0.03;
        unit.flying = true;
        unit.hit_size = 11.0;
        unit.target_air = false;
        unit.engine_offset = 7.8;
        unit.range = 140.0;
        unit.face_target = false;
        unit.auto_drop_bombs = true;
        unit.armor = 3.0;
        unit.item_capacity = 0;
        unit.target_flags = vec![Some(BlockFlag::Factory), None];
        unit.circle_target = true;
        unit.omni_movement = false;
        unit.rotate_speed = 4.5;
        unit.circle_target_radius = 40.0;
        unit.move_sound = "loopThruster".into();
        unit.move_sound_pitch_min = 0.6;
        unit.move_sound_volume = 0.4;
        let mut weapon = Weapon::new("");
        weapon.min_shoot_velocity = 1.0;
        weapon.x = 3.0;
        weapon.shoot_y = 0.0;
        weapon.reload = 12.0;
        weapon.shoot_cone = 180.0;
        weapon.eject_effect = "none".into();
        weapon.inaccuracy = 15.0;
        weapon.ignore_rotation = true;
        weapon.shoot_sound = "shootHorizon".into();
        weapon.sound_pitch_max = 1.2;
        let mut bullet = BombBulletType::new(27.0, 25.0);
        bullet.basic.width = 10.0;
        bullet.basic.height = 14.0;
        bullet.basic.base.hit_effect = "flakExplosion".into();
        bullet.basic.base.shoot_effect = "none".into();
        bullet.basic.base.smoke_effect = "none".into();
        bullet.basic.base.status = registry
            .id(ContentType::Status, "blasted")
            .expect("status effects load before units");
        bullet.basic.base.status_duration = 60.0;
        bullet.basic.base.damage = bullet.basic.base.splash_damage * 0.5;
        weapon.bullet = combat.register_bomb(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn zenith(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::ZENITH, "zenith");
        unit.constructor = UnitEntityKind::Unit;
        unit.health = 700.0;
        unit.speed = 1.7;
        unit.accel = 0.04;
        unit.drag = 0.016;
        unit.flying = true;
        unit.range = 140.0;
        unit.hit_size = 20.0;
        unit.low_altitude = true;
        unit.force_multi_target = true;
        unit.armor = 5.0;
        unit.target_flags = vec![
            Some(BlockFlag::LaunchPad),
            Some(BlockFlag::Storage),
            Some(BlockFlag::Battery),
            None,
        ];
        unit.engine_offset = 12.0;
        unit.engine_size = 3.0;
        let mut weapon = Weapon::new("zenith-missiles");
        weapon.reload = 40.0;
        weapon.x = 7.0;
        weapon.rotate = true;
        weapon.shake = 1.0;
        weapon.shoot = Pattern::Single(ShootPattern {
            shots: 2,
            ..ShootPattern::default()
        });
        weapon.inaccuracy = 5.0;
        weapon.velocity_rnd = 0.2;
        weapon.shoot_sound = "shootMissileLong".into();
        let mut bullet = MissileBulletType::new(3.0, 14.0);
        bullet.basic.width = 8.0;
        bullet.basic.height = 8.0;
        bullet.basic.shrink_y = 0.0;
        bullet.basic.base.drag = -0.003;
        bullet.basic.base.homing_range = 60.0;
        bullet.basic.base.scale_keep_velocity = true;
        bullet.basic.base.splash_damage_radius = 25.0;
        bullet.basic.base.splash_damage = 15.0;
        bullet.basic.base.lifetime = 50.0;
        bullet.basic.base.trail_color = Pal::UNIT_BACK;
        bullet.basic.back_color = Pal::UNIT_BACK;
        bullet.basic.front_color = Pal::UNIT_FRONT;
        bullet.basic.base.hit_effect = "blastExplosion".into();
        bullet.basic.base.despawn_effect = "blastExplosion".into();
        bullet.basic.base.weave_scale = 6.0;
        bullet.basic.base.weave_mag = 1.0;
        weapon.bullet = combat.register_missile(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn poly(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::POLY, "poly");
        unit.constructor = UnitEntityKind::Unit;
        unit.default_command = Some(
            registry
                .id(ContentType::UnitCommand, "rebuild")
                .expect("unit commands load before units"),
        );
        unit.flying = true;
        unit.drag = 0.05;
        unit.speed = 2.6;
        unit.rotate_speed = 15.0;
        unit.accel = 0.1;
        unit.range = 130.0;
        unit.health = 400.0;
        unit.build_speed = 0.4;
        unit.engine_offset = 6.5;
        unit.hit_size = 9.0;
        unit.low_altitude = true;
        unit.mine_tier = 2;
        unit.mine_speed = 3.5;
        unit.wreck_sound_volume = 0.9;
        unit.abilities
            .push(Ability::RepairField(RepairFieldAbility::new(
                5.0,
                60.0 * 8.0,
                50.0,
            )));
        let mut weapon = Weapon::new("poly-weapon");
        weapon.top = false;
        weapon.y = -2.5;
        weapon.x = 3.75;
        weapon.reload = 30.0;
        weapon.eject_effect = "none".into();
        weapon.recoil = 2.0;
        weapon.shoot_sound = "shootMissilePlasmaShort".into();
        weapon.velocity_rnd = 0.5;
        weapon.inaccuracy = 15.0;
        weapon.alternate = true;
        let mut bullet = MissileBulletType::new(4.0, 12.0);
        bullet.basic.base.homing_power = 0.08;
        bullet.basic.base.weave_mag = 4.0;
        bullet.basic.base.weave_scale = 4.0;
        bullet.basic.base.lifetime = 50.0;
        bullet.basic.base.scale_keep_velocity = true;
        bullet.basic.base.shoot_effect = "shootHeal".into();
        bullet.basic.base.smoke_effect = "hitLaser".into();
        bullet.basic.base.hit_effect = "hitLaser".into();
        bullet.basic.base.despawn_effect = "hitLaser".into();
        bullet.basic.front_color = Color::WHITE;
        bullet.basic.base.hit_sound = "none".into();
        bullet.basic.base.heal_percent = 5.5;
        bullet.basic.base.collides_team = true;
        bullet.basic.base.reflectable = false;
        bullet.basic.back_color = Pal::HEAL;
        bullet.basic.base.trail_color = Pal::HEAL;
        weapon.bullet = combat.register_missile(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn mega(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::MEGA, "mega");
        unit.constructor = UnitEntityKind::Payload;
        unit.default_command = Some(
            registry
                .id(ContentType::UnitCommand, "repair")
                .expect("unit commands load before units"),
        );
        unit.mine_tier = 3;
        unit.mine_speed = 4.0;
        unit.health = 460.0;
        unit.armor = 3.0;
        unit.speed = 2.5;
        unit.accel = 0.06;
        unit.drag = 0.017;
        unit.low_altitude = true;
        unit.flying = true;
        unit.engine_offset = 10.5;
        unit.face_target = false;
        unit.hit_size = 16.05;
        unit.engine_size = 3.0;
        unit.payload_capacity = (2.0 * 2.0) * TILE_SIZE * TILE_SIZE;
        unit.build_speed = 2.6;
        unit.is_enemy = false;
        for (reload, x, y, damage, heal_percent) in
            [(24.0, 8.0, -6.0, 10.0, 5.5), (15.0, 4.0, 5.0, 8.0, 3.0)]
        {
            let mut weapon = Weapon::new("heal-weapon-mount");
            weapon.shoot_sound = "shootLaser".into();
            weapon.reload = reload;
            weapon.x = x;
            weapon.y = y;
            weapon.rotate = true;
            let mut bullet = LaserBoltBulletType::new(5.2, damage);
            bullet.basic.base.lifetime = 35.0;
            bullet.basic.base.heal_percent = heal_percent;
            bullet.basic.base.collides_team = true;
            bullet.basic.back_color = Pal::HEAL;
            bullet.basic.front_color = Color::WHITE;
            weapon.bullet = combat.register_laser_bolt(bullet);
            unit.weapons.push(weapon);
        }
        unit
    }

    fn core_flyer(id: ContentId, name: &str) -> UnitType {
        let mut unit = UnitType::new(id, name);
        unit.constructor = UnitEntityKind::Unit;
        unit.controller = ControllerSelection::AiTeamOrCommand(ControllerFactory::Builder {
            always_flee: true,
            flee_range: 400.0,
            only_assist: false,
        });
        unit.is_enemy = false;
        unit.target_buildings_mobile = false;
        unit.low_altitude = true;
        unit.flying = true;
        unit.drag = 0.05;
        unit.fog_radius = 0.0;
        unit.engine_offset = 6.0;
        unit
    }
    fn core_bolt(
        speed: f32,
        height: f32,
        lifetime: f32,
        trail_length: i32,
        homing: f32,
    ) -> LaserBoltBulletType {
        let mut bullet = LaserBoltBulletType::new(speed, 11.0);
        bullet.basic.base.scale_keep_velocity = true;
        bullet.width = 1.5;
        bullet.height = height;
        bullet.basic.base.hit_effect = "hitBulletColor".into();
        bullet.basic.base.despawn_effect = "hitBulletColor".into();
        bullet.basic.base.trail_width = 1.2;
        bullet.basic.base.trail_length = trail_length;
        bullet.basic.base.shoot_effect = "shootSmallColor".into();
        bullet.basic.base.smoke_effect = "hitLaserColor".into();
        bullet.basic.back_color = Pal::YELLOW_BOLT_FRONT;
        bullet.basic.base.trail_color = Pal::YELLOW_BOLT_FRONT;
        bullet.basic.base.hit_color = Pal::YELLOW_BOLT_FRONT;
        bullet.basic.front_color = Color::WHITE;
        bullet.basic.base.light_color = Pal::YELLOW_BOLT_FRONT;
        bullet.basic.base.lifetime = lifetime;
        bullet.basic.base.building_damage_multiplier = 0.0;
        bullet.basic.base.homing_power = homing;
        bullet
    }
    fn alpha(combat: &mut CombatWorld) -> UnitType {
        let mut unit = Self::core_flyer(Self::ALPHA, "alpha");
        unit.mine_speed = 6.5;
        unit.mine_tier = 1;
        unit.build_speed = 0.5;
        unit.speed = 3.0;
        unit.rotate_speed = 15.0;
        unit.accel = 0.1;
        unit.item_capacity = 30;
        unit.health = 150.0;
        unit.hit_size = 8.0;
        unit.always_unlocked = true;
        unit.wreck_sound_volume = 0.8;
        unit.death_sound_volume = 0.7;
        let mut weapon = Weapon::new("small-basic-weapon");
        weapon.reload = 17.0;
        weapon.x = 2.75;
        weapon.y = 1.0;
        weapon.top = false;
        weapon.shoot_sound = "shootAlpha".into();
        weapon.bullet = combat.register_laser_bolt(Self::core_bolt(2.5, 4.5, 60.0, 3, 0.02));
        unit.weapons.push(weapon);
        unit
    }
    fn beta(combat: &mut CombatWorld) -> UnitType {
        let mut unit = Self::core_flyer(Self::BETA, "beta");
        unit.mine_speed = 7.0;
        unit.mine_tier = 1;
        unit.build_speed = 0.75;
        unit.speed = 3.3;
        unit.rotate_speed = 17.0;
        unit.accel = 0.1;
        unit.item_capacity = 50;
        unit.health = 170.0;
        unit.hit_size = 9.0;
        let mut weapon = Weapon::new("small-mount-weapon");
        weapon.top = false;
        weapon.reload = 20.0;
        weapon.x = 3.0;
        weapon.y = 1.0;
        weapon.recoil = 1.0;
        weapon.shoot = Pattern::Single(ShootPattern {
            shots: 2,
            shot_delay: 4.0,
            ..ShootPattern::default()
        });
        weapon.shoot_sound = "shootAlpha".into();
        weapon.bullet = combat.register_laser_bolt(Self::core_bolt(3.0, 4.5, 60.0, 3, 0.03));
        unit.weapons.push(weapon);
        unit
    }
    fn gamma(combat: &mut CombatWorld) -> UnitType {
        let mut unit = Self::core_flyer(Self::GAMMA, "gamma");
        unit.mine_speed = 8.0;
        unit.mine_tier = 2;
        unit.build_speed = 1.0;
        unit.speed = 3.55;
        unit.rotate_speed = 19.0;
        unit.accel = 0.11;
        unit.item_capacity = 70;
        unit.health = 220.0;
        unit.hit_size = 11.0;
        let mut weapon = Weapon::new("small-mount-weapon");
        weapon.top = false;
        weapon.reload = 15.0;
        weapon.x = 1.0;
        weapon.y = 2.0;
        let mut shoot = ShootSpread::new(2, 2.0);
        shoot.base.shot_delay = 3.0;
        weapon.shoot = Pattern::Spread(shoot);
        weapon.inaccuracy = 3.0;
        weapon.shoot_sound = "shootAlpha".into();
        weapon.bullet = combat.register_laser_bolt(Self::core_bolt(3.5, 5.0, 70.0, 4, 0.04));
        unit.weapons.push(weapon);
        unit
    }

    fn nova(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::NOVA, "nova");
        unit.constructor = UnitEntityKind::Mech;
        unit.can_boost = true;
        unit.boost_multiplier = 2.0;
        unit.speed = 0.55;
        unit.hit_size = 8.0;
        unit.health = 200.0;
        unit.build_speed = 0.3;
        unit.armor = 1.0;
        let mut repair = RepairFieldAbility::new(20.0, 60.0 * 2.0, 100.0);
        repair.same_type_heal_mult = 0.15;
        repair.max_targets = 6;
        repair.smart_heal = true;
        repair.smart_downtime = 60.0 * 4.0;
        unit.abilities.push(Ability::RepairField(repair));
        let mut weapon = Weapon::new("heal-weapon");
        weapon.top = false;
        weapon.shoot_y = 2.0;
        weapon.reload = 30.0;
        weapon.x = 4.5;
        weapon.alternate = false;
        weapon.eject_effect = "none".into();
        weapon.recoil = 2.0;
        weapon.shoot_sound = "shootLaser".into();
        let mut bullet = LaserBoltBulletType::new(5.2, 13.0);
        bullet.basic.base.lifetime = 30.0;
        bullet.basic.base.heal_percent = 5.0;
        bullet.basic.base.pierce = true;
        bullet.basic.base.pierce_building = true;
        bullet.basic.base.pierce_cap = 2;
        bullet.basic.base.collides_team = true;
        bullet.basic.back_color = Pal::HEAL;
        bullet.basic.front_color = Color::WHITE;
        weapon.bullet = combat.register_laser_bolt(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn crawler(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::CRAWLER, "crawler");
        unit.constructor = UnitEntityKind::Mech;
        unit.research_cost_multiplier = 0.5;
        unit.ai_controller = Some(ControllerFactory::Suicide);
        unit.speed = 1.0;
        unit.hit_size = 8.0;
        unit.health = 150.0;
        unit.mech_side_sway = 0.25;
        unit.range = 40.0;
        unit.step_sound = "walkerStepTiny".into();
        unit.step_sound_volume = 0.2;
        // The Java weapon initializer resolves this field on its enclosing UnitType.
        unit.target_under_blocks = false;
        let mut weapon = Weapon::new("");
        weapon.shoot_on_death = true;
        weapon.reload = 24.0;
        weapon.shoot_cone = 180.0;
        weapon.eject_effect = "none".into();
        weapon.shoot_sound = "explosionCrawler".into();
        weapon.shoot_sound_volume = 0.4;
        weapon.x = 0.0;
        weapon.shoot_y = 0.0;
        weapon.mirror = false;
        let mut bullet = BulletType::default();
        bullet.collides_tiles = false;
        bullet.collides = false;
        bullet.range_override = 25.0;
        bullet.hit_effect = "pulverize".into();
        bullet.speed = 0.0;
        bullet.splash_damage_radius = 44.0;
        bullet.instant_disappear = true;
        bullet.splash_damage = 80.0;
        bullet.building_damage_multiplier = 0.68;
        bullet.kill_shooter = true;
        bullet.hittable = false;
        bullet.collides_air = true;
        weapon.bullet = combat.register_type(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn block() -> UnitType {
        let mut unit = UnitType::new(Self::BLOCK, "block");
        unit.constructor = UnitEntityKind::Block;
        unit.speed = 0.0;
        unit.hit_size = 0.0;
        unit.health = 1.0;
        unit.rotate_speed = 360.0;
        unit.item_capacity = 0;
        unit.hidden = true;
        unit.internal = true;
        unit
    }
    fn manifold() -> UnitType {
        let mut unit = ErekirUnitType::new(Self::MANIFOLD, "manifold");
        unit.constructor = UnitEntityKind::BuildingTetherPayload;
        unit.controller = ControllerSelection::Always(ControllerFactory::Cargo);
        unit.is_enemy = false;
        unit.allowed_in_payloads = false;
        unit.logic_controllable = false;
        unit.player_controllable = false;
        unit.env_disabled = 0;
        unit.payload_capacity = 0.0;
        unit.low_altitude = false;
        unit.flying = true;
        unit.drag = 0.06;
        unit.speed = 3.5;
        unit.rotate_speed = 9.0;
        unit.accel = 0.1;
        unit.item_capacity = 100;
        unit.health = 200.0;
        unit.hit_size = 11.0;
        unit.engine_size = 2.3;
        unit.engine_offset = 6.5;
        unit.hidden = true;
        unit.set_engines_mirror(&[UnitEngine::new(24.0 / 4.0, -24.0 / 4.0, 2.3, 315.0)]);
        unit
    }
    fn assembly_drone() -> UnitType {
        let mut unit = ErekirUnitType::new(Self::ASSEMBLY_DRONE, "assembly-drone");
        unit.constructor = UnitEntityKind::BuildingTetherPayload;
        unit.controller = ControllerSelection::Always(ControllerFactory::Assembler);
        unit.flying = true;
        unit.drag = 0.06;
        unit.accel = 0.11;
        unit.speed = 1.3;
        unit.health = 90.0;
        unit.engine_size = 2.0;
        unit.engine_offset = 6.5;
        unit.payload_capacity = 0.0;
        unit.targetable = false;
        unit.bounded = false;
        unit.outline_color = Pal::DARK_OUTLINE;
        unit.is_enemy = false;
        unit.hidden = true;
        unit.use_unit_cap = false;
        unit.logic_controllable = false;
        unit.player_controllable = false;
        unit.allowed_in_payloads = false;
        unit.create_wreck = false;
        unit.env_enabled = env::ANY;
        unit.env_disabled = env::NONE;
        unit
    }

    fn risso(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::RISSO, "risso");
        unit.constructor = UnitEntityKind::WaterMove;
        unit.speed = 1.1;
        unit.drag = 0.13;
        unit.hit_size = 10.0;
        unit.health = 280.0;
        unit.armor = 2.0;
        unit.accel = 0.4;
        unit.rotate_speed = 3.3;
        unit.face_target = false;
        unit.trail_length = 20;
        unit.wave_trail_x = 4.0;
        unit.trail_scl = 1.3;
        unit.move_sound_volume = 0.4;
        unit.move_sound = "shipMove".into();
        let mut weapon = Weapon::new("mount-weapon");
        weapon.reload = 13.0;
        weapon.x = 4.0;
        weapon.shoot_y = 4.0;
        weapon.y = 1.5;
        weapon.rotate = true;
        weapon.eject_effect = "casing1".into();
        let mut bullet = BasicBulletType::new(2.5, 9.0);
        bullet.width = 7.0;
        bullet.height = 9.0;
        bullet.base.lifetime = 60.0;
        bullet.base.ammo_multiplier = 2.0;
        weapon.bullet = combat.register_basic(bullet);
        unit.weapons.push(weapon);
        let mut weapon = Weapon::new("missiles-mount");
        weapon.mirror = false;
        weapon.reload = 25.0;
        weapon.x = 0.0;
        weapon.y = -5.0;
        weapon.rotate = true;
        weapon.eject_effect = "casing1".into();
        weapon.shoot_sound = "shootMissileShort".into();
        let mut bullet = MissileBulletType::new(2.7, 12.0);
        bullet.basic.base.keep_velocity = true;
        bullet.basic.width = 8.0;
        bullet.basic.height = 8.0;
        bullet.basic.shrink_y = 0.0;
        bullet.basic.base.drag = -0.003;
        bullet.basic.base.homing_range = 60.0;
        bullet.basic.base.splash_damage_radius = 25.0;
        bullet.basic.base.splash_damage = 10.0;
        bullet.basic.base.lifetime = 65.0;
        bullet.basic.base.trail_color = Color::GRAY;
        bullet.basic.back_color = Pal::BULLET_YELLOW_BACK;
        bullet.basic.front_color = Pal::BULLET_YELLOW;
        bullet.basic.base.hit_effect = "blastExplosion".into();
        bullet.basic.base.despawn_effect = "blastExplosion".into();
        bullet.basic.base.weave_scale = 8.0;
        bullet.basic.base.weave_mag = 2.0;
        weapon.bullet = combat.register_missile(bullet);
        unit.weapons.push(weapon);
        unit
    }

    fn stell(combat: &mut CombatWorld) -> UnitType {
        let mut unit = TankUnitType::new(Self::STELL, "stell");
        unit.constructor = UnitEntityKind::Tank;
        unit.hit_size = 12.0; unit.tread_pull_offset = 3; unit.speed = 0.75; unit.rotate_speed = 3.5;
        unit.health = 850.0; unit.armor = 6.0; unit.item_capacity = 0; unit.floor_multiplier = 0.95;
        unit.tread_rects = vec![crate::arc::math::geom::Rect::new(12.0 - 32.0, 7.0 - 32.0, 14.0, 51.0)];
        unit.research_cost_multiplier = 0.0; unit.tank_move_volume *= 0.32; unit.tank_move_sound = "tankMoveSmall".into();
        let mut weapon = Weapon::new("stell-weapon");
        weapon.shoot_sound = "shootStell".into(); weapon.layer_offset = 0.0001;
        weapon.reload = 50.0; weapon.shoot_y = 4.5; weapon.recoil = 1.0;
        weapon.rotate = true; weapon.rotate_speed = 2.2; weapon.mirror = false;
        weapon.x = 0.0; weapon.y = -0.75; weapon.heat_color = Color::rgba8888(0xf9350fff); weapon.cooldown_time = 30.0;
        let mut bullet = BasicBulletType::with_sprite(4.0, 40.0, "missile-large");
        bullet.base.smoke_effect = "shootBigSmoke".into(); bullet.base.shoot_effect = "shootBigColor".into();
        bullet.width = 5.0; bullet.height = 7.0; bullet.base.lifetime = 40.0; bullet.base.hit_size = 4.0;
        bullet.base.hit_color = Color::rgba8888(0xfeb380ff); bullet.back_color = bullet.base.hit_color; bullet.base.trail_color = bullet.base.hit_color;
        bullet.front_color = Color::WHITE; bullet.base.trail_width = 1.7; bullet.base.trail_length = 5;
        bullet.base.despawn_effect = "hitBulletColor".into(); bullet.base.hit_effect = "hitBulletColor".into();
        weapon.bullet = combat.register_basic(bullet); unit.weapons.push(weapon);
        unit
    }

    fn renale() -> UnitType {
        let mut unit = NeoplasmUnitType::new(Self::RENALE, "renale");
        unit.constructor = UnitEntityKind::Crawl;
        unit.health = 500.0; unit.armor = 2.0; unit.hit_size = 9.0; unit.omni_movement = false;
        unit.rotate_speed = 2.5; unit.drown_time_multiplier = 1.75; unit.segments = 3;
        unit.draw_body = false; unit.hidden = true; unit.crush_damage = 0.5;
        unit.ai_controller = Some(ControllerFactory::Hug); unit.target_air = false;
        unit.segment_scl = 3.0; unit.segment_phase = 5.0; unit.segment_mag = 0.5; unit.speed = 1.2;
        unit
    }

    fn quad(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::QUAD, "quad");
        unit.constructor = UnitEntityKind::Payload;
        unit.armor = 10.0; unit.health = 6000.0; unit.speed = 1.2; unit.rotate_speed = 2.0;
        unit.accel = 0.05; unit.drag = 0.017; unit.low_altitude = false; unit.flying = true;
        unit.auto_drop_bombs = true; unit.circle_target = true; unit.engine_offset = 13.0; unit.engine_size = 7.0;
        unit.face_target = false; unit.hit_size = 36.0; unit.payload_capacity = 9.0 * TILE_SIZE * TILE_SIZE;
        unit.build_speed = 2.5; unit.build_beam_offset = 23.0; unit.range = 140.0; unit.target_air = false;
        unit.target_flags = vec![Some(BlockFlag::Battery), Some(BlockFlag::Factory), None]; unit.loop_sound = "loopHover".into();
        let mut weapon = Weapon::new("");
        weapon.x = 0.0; weapon.y = 0.0; weapon.mirror = false; weapon.reload = 55.0;
        weapon.min_shoot_velocity = 0.01; weapon.sound_pitch_min = 1.0; weapon.shoot_sound = "shootQuad".into();
        // These assignments in the anonymous bullet initializer bind to the enclosing Weapon.
        weapon.ignore_rotation = true; weapon.shoot_cone = 180.0; weapon.eject_effect = "none".into();
        let mut bullet = BasicBulletType::default();
        bullet.sprite = "large-bomb".into(); bullet.width = 120.0 / 4.0; bullet.height = 120.0 / 4.0;
        bullet.base.max_range = 30.0; bullet.back_color = Pal::HEAL; bullet.front_color = Color::WHITE; bullet.mix_color_to = Color::WHITE;
        bullet.base.hit_sound = "explosionQuad".into(); bullet.base.hit_sound_volume = 0.9; bullet.base.hit_shake = 4.0;
        bullet.base.collides_air = false; bullet.base.lifetime = 70.0; bullet.base.despawn_effect = "greenBomb".into();
        bullet.base.hit_effect = "massiveExplosion".into(); bullet.base.keep_velocity = false; bullet.spin = 2.0;
        bullet.shrink_x = 0.7; bullet.shrink_y = 0.7; bullet.base.speed = 0.0; bullet.base.collides = false;
        bullet.base.heal_percent = 15.0; bullet.base.splash_damage = 220.0; bullet.base.splash_damage_radius = 80.0;
        bullet.base.damage = bullet.base.splash_damage * 0.7;
        weapon.bullet = combat.register_basic(bullet); unit.weapons.push(weapon);
        unit
    }
    fn oct() -> UnitType {
        let mut unit = UnitType::new(Self::OCT, "oct");
        unit.constructor = UnitEntityKind::Payload; unit.ai_controller = Some(ControllerFactory::Defender);
        unit.armor = 20.0; unit.health = 24000.0; unit.speed = 0.8; unit.rotate_speed = 1.0;
        unit.accel = 0.04; unit.drag = 0.018; unit.flying = true; unit.engine_offset = 46.0; unit.engine_size = 7.8;
        unit.face_target = false; unit.hit_size = 66.0; unit.payload_capacity = (5.5 * 5.5) * TILE_SIZE * TILE_SIZE;
        unit.build_speed = 4.0; unit.draw_shields = false; unit.low_altitude = true; unit.build_beam_offset = 43.0;
        unit.loop_sound = "loopHover".into();
        let mut force = ForceFieldAbility::with_polygon(140.0, 4.0, 7000.0, 60.0 * 8.0, 8, 0.0);
        force.break_sound = "shieldBreak".into();
        unit.abilities.push(Ability::ForceField(force));
        unit.abilities.push(Ability::RepairField(RepairFieldAbility::new(130.0, 60.0 * 2.0, 140.0)));
        unit
    }

    fn fortress(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::FORTRESS, "fortress");
        unit.constructor = UnitEntityKind::Mech;
        unit.speed = 0.43; unit.hit_size = 13.0; unit.rotate_speed = 3.0; unit.target_air = false;
        unit.health = 900.0; unit.armor = 9.0; unit.mech_front_sway = 0.55;
        unit.step_sound = "mechStepSmall".into(); unit.step_sound_pitch = 0.8; unit.step_sound_volume = 0.65;
        let mut weapon = Weapon::new("artillery");
        weapon.top = false; weapon.y = 1.0; weapon.x = 9.0; weapon.reload = 60.0; weapon.recoil = 4.0;
        weapon.shake = 2.0; weapon.eject_effect = "casing2".into(); weapon.shoot_sound = "shootArtillery".into();
        let mut bullet = ArtilleryBulletType::with_sprite(2.0, 20.0, "shell");
        bullet.basic.base.hit_effect = "blastExplosion".into(); bullet.basic.base.knockback = 0.8;
        bullet.basic.base.lifetime = 120.0 - (35.0 - 8.0) / 2.0; bullet.basic.base.max_range = 240.0;
        bullet.basic.width = 14.0; bullet.basic.height = 14.0; bullet.basic.base.collides = true; bullet.basic.base.collides_tiles = true;
        bullet.basic.base.splash_damage_radius = 35.0; bullet.basic.base.splash_damage = 80.0;
        bullet.basic.back_color = Pal::BULLET_YELLOW_BACK; bullet.basic.front_color = Pal::BULLET_YELLOW;
        weapon.bullet = combat.register_artillery(bullet); unit.weapons.push(weapon);
        unit
    }

    fn precept(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = TankUnitType::new(Self::PRECEPT, "precept");
        unit.constructor = UnitEntityKind::Tank;
        unit.hit_size = 24.0; unit.tread_pull_offset = 5; unit.speed = 0.64; unit.rotate_speed = 1.5;
        unit.health = 5000.0; unit.armor = 11.0; unit.item_capacity = 0; unit.floor_multiplier = 0.65;
        unit.drown_time_multiplier = 1.2; unit.immunities.extend(["burning", "melting"].map(|name| registry.id(ContentType::Status, name).expect("status effects load before units")));
        unit.tread_rects = vec![crate::arc::math::geom::Rect::new(16.0 - 60.0, 48.0 - 70.0, 30.0, 75.0), crate::arc::math::geom::Rect::new(44.0 - 60.0, 17.0 - 70.0, 17.0, 60.0)];
        unit.crush_fragile = true; unit.research_cost_multiplier = 0.0;
        let mut weapon = Weapon::new("precept-weapon");
        weapon.shoot_sound = "explosionDull".into(); weapon.layer_offset = 0.0001; weapon.reload = 80.0;
        weapon.shoot_y = 16.0; weapon.recoil = 3.0; weapon.rotate = true; weapon.rotate_speed = 1.625;
        weapon.mirror = false; weapon.shoot_cone = 2.0; weapon.x = 0.0; weapon.y = -1.0;
        weapon.heat_color = Color::rgba8888(0xf9350fff); weapon.cooldown_time = 30.0;
        let mut bullet = BasicBulletType::with_sprite(7.0, 120.0, "missile-large");
        bullet.width = 7.5; bullet.height = 13.0; bullet.base.lifetime = 28.0; bullet.base.hit_size = 6.0;
        bullet.base.pierce_cap = 2; bullet.base.pierce = true; bullet.base.pierce_building = true;
        bullet.base.hit_color = Color::rgba8888(0xfeb380ff); bullet.back_color = bullet.base.hit_color; bullet.base.trail_color = bullet.base.hit_color;
        bullet.front_color = Color::WHITE; bullet.base.trail_width = 2.8; bullet.base.trail_length = 8;
        bullet.base.hit_effect = "blastExplosion".into(); bullet.base.despawn_effect = "blastExplosion".into();
        bullet.base.shoot_effect = "shootTitan".into(); bullet.base.smoke_effect = "shootSmokeTitan".into();
        bullet.base.splash_damage_radius = 20.0; bullet.base.splash_damage = 50.0;
        bullet.base.trail_effect = "hitSquaresColor".into(); bullet.base.trail_rotation = true; bullet.base.trail_interval = 3.0;
        bullet.base.frag_bullets = 4;
        let parent_id = combat.bullet_types.len() as ContentId;
        bullet.base.frag_bullet = Some(parent_id + 1);
        let mut fragment = BasicBulletType::with_sprite(5.0, 35.0, "missile-large");
        fragment.width = 5.0; fragment.height = 7.0; fragment.base.lifetime = 15.0; fragment.base.hit_size = 4.0;
        fragment.base.pierce_cap = 3; fragment.base.pierce = true; fragment.base.pierce_building = true;
        fragment.base.hit_color = Color::rgba8888(0xfeb380ff); fragment.back_color = fragment.base.hit_color; fragment.base.trail_color = fragment.base.hit_color;
        fragment.front_color = Color::WHITE; fragment.base.trail_width = 1.7; fragment.base.trail_length = 3;
        fragment.base.drag = 0.01; fragment.base.despawn_effect = "hitBulletColor".into(); fragment.base.hit_effect = "hitBulletColor".into();
        combat.register_definitions(vec![bullet.into(), fragment.into()]);
        weapon.bullet = parent_id; unit.weapons.push(weapon);
        unit
    }

    fn reign(combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::REIGN, "reign");
        unit.constructor = UnitEntityKind::Mech;
        unit.speed = 0.4; unit.hit_size = 30.0; unit.rotate_speed = 1.65; unit.health = 24000.0; unit.armor = 30.0;
        unit.mech_step_particles = true; unit.step_shake = 0.75; unit.drown_time_multiplier = 1.6;
        unit.mech_front_sway = 1.9; unit.mech_side_sway = 0.6; unit.step_sound = "mechStepHeavy".into();
        unit.step_sound_pitch = 0.9; unit.step_sound_volume = 0.45;
        let mut weapon = Weapon::new("reign-weapon");
        weapon.top = false; weapon.y = 1.0; weapon.x = 21.5; weapon.shoot_y = 11.0;
        weapon.reload = 9.0; weapon.recoil = 5.0; weapon.shake = 2.0;
        weapon.eject_effect = "casing4".into(); weapon.shoot_sound = "shootReign".into();
        let mut bullet = BasicBulletType::new(13.0, 80.0);
        bullet.base.pierce = true; bullet.base.pierce_cap = 10; bullet.width = 14.0; bullet.height = 33.0;
        bullet.base.lifetime = 15.0; bullet.base.shoot_effect = "shootBig".into(); bullet.base.frag_velocity_min = 0.4;
        bullet.base.hit_effect = "blastExplosion".into(); bullet.base.splash_damage = 18.0; bullet.base.splash_damage_radius = 13.0;
        bullet.base.frag_bullets = 3; bullet.base.frag_life_min = 0.0; bullet.base.frag_random_spread = 30.0; bullet.base.despawn_sound = "explosion".into();
        let parent_id = combat.bullet_types.len() as ContentId; bullet.base.frag_bullet = Some(parent_id + 1);
        let mut fragment = BasicBulletType::new(9.0, 20.0);
        fragment.width = 10.0; fragment.height = 10.0; fragment.base.pierce = true; fragment.base.pierce_building = true;
        fragment.base.pierce_cap = 3; fragment.base.lifetime = 20.0; fragment.base.hit_effect = "flakExplosion".into();
        fragment.base.splash_damage = 15.0; fragment.base.splash_damage_radius = 10.0;
        combat.register_definitions(vec![bullet.into(), fragment.into()]); weapon.bullet = parent_id; unit.weapons.push(weapon);
        unit
    }

    fn vanquish(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = TankUnitType::new(Self::VANQUISH, "vanquish");
        unit.constructor = UnitEntityKind::Tank;
        unit.hit_size = 28.0; unit.tread_pull_offset = 4; unit.speed = 0.63; unit.health = 11000.0;
        unit.armor = 20.0; unit.item_capacity = 0; unit.crush_damage = 13.0 / 5.0; unit.floor_multiplier = 0.5;
        unit.drown_time_multiplier = 1.25; unit.immunities.extend(["burning", "melting"].map(|name| registry.id(ContentType::Status, name).expect("status effects load before units")));
        unit.crush_fragile = true; unit.tread_rects = vec![crate::arc::math::geom::Rect::new(22.0 - 154.0 / 2.0, 16.0 - 154.0 / 2.0, 28.0, 130.0)];
        unit.tank_move_volume *= 1.25; unit.tank_move_sound = "tankMoveHeavy".into();
        let color = Color::rgba8888(0xfeb380ff);
        let mut weapon = Weapon::new("vanquish-weapon");
        weapon.shoot_sound = "shootTank".into(); weapon.layer_offset = 0.0001; weapon.reload = 80.0;
        weapon.shoot_y = 71.0 / 4.0; weapon.shake = 5.0; weapon.recoil = 4.0; weapon.rotate = true;
        weapon.rotate_speed = 1.0; weapon.mirror = false; weapon.x = 0.0; weapon.y = 0.0; weapon.shadow = 28.0;
        weapon.heat_color = Color::rgba8888(0xf9350fff); weapon.cooldown_time = 80.0;
        let mut bullet = BasicBulletType::with_sprite(8.0, 150.0, "missile-large");
        bullet.width = 9.5; bullet.height = 18.0; bullet.base.lifetime = 16.0; bullet.base.hit_size = 6.0;
        bullet.base.shoot_effect = "shootTitan".into(); bullet.base.smoke_effect = "shootSmokeTitan".into();
        bullet.base.pierce_cap = 2; bullet.base.pierce = true; bullet.base.pierce_building = true;
        bullet.base.hit_color = color; bullet.back_color = color; bullet.base.trail_color = color; bullet.front_color = Color::WHITE;
        bullet.base.trail_width = 3.1; bullet.base.trail_length = 8; bullet.base.hit_effect = "blastExplosion".into(); bullet.base.despawn_effect = "blastExplosion".into();
        bullet.base.splash_damage_radius = 20.0; bullet.base.splash_damage = 50.0; bullet.base.max_range = 190.0;
        bullet.base.frag_on_hit = false; bullet.base.pierce_frag_cap = 1; bullet.base.frag_random_spread = 0.0;
        bullet.base.frag_spread = 10.0; bullet.base.frag_bullets = 5; bullet.base.frag_velocity_min = 1.0; bullet.base.despawn_sound = "explosionDull".into();
        let parent_id = combat.bullet_types.len() as ContentId; bullet.base.frag_bullet = Some(parent_id + 1);
        let mut fragment = BasicBulletType::with_sprite(8.0, 35.0, "missile-large");
        fragment.width = 8.0; fragment.height = 16.0; fragment.base.lifetime = 10.0; fragment.base.hit_size = 4.0;
        fragment.base.hit_color = color; fragment.back_color = color; fragment.base.trail_color = color; fragment.front_color = Color::WHITE;
        fragment.base.trail_width = 2.8; fragment.base.trail_length = 6; fragment.base.hit_effect = "blastExplosion".into(); fragment.base.despawn_effect = "blastExplosion".into();
        fragment.base.splash_damage_radius = 10.0; fragment.base.splash_damage = 20.0;
        combat.register_definitions(vec![bullet.into(), fragment.into()]); weapon.bullet = parent_id; unit.weapons.push(weapon);
        for (index, y) in [34.0 / 4.0, -36.0 / 4.0].into_iter().enumerate() {
            let mut weapon = Weapon::new("vanquish-point-weapon");
            weapon.reload = 22.0 + index as f32 * 5.0; weapon.x = 48.0 / 4.0; weapon.y = y; weapon.shoot_y = 5.5;
            weapon.recoil = 2.0; weapon.rotate = true; weapon.rotate_speed = 2.0; weapon.shoot_sound = "shootStell".into();
            let mut bullet = BasicBulletType::with_sprite(12.0, 50.0, "missile-large");
            bullet.width = 6.5; bullet.height = 11.0; bullet.shrink_y = 0.0; bullet.shrink_x = 0.2;
            bullet.base.lifetime = 15.0; bullet.base.shoot_effect = "sparkShoot".into(); bullet.base.smoke_effect = "shootBigSmoke".into();
            bullet.base.hit_color = color; bullet.back_color = color; bullet.base.trail_color = color; bullet.front_color = Color::WHITE;
            bullet.base.trail_width = 2.5; bullet.base.trail_length = 5;
            bullet.base.hit_effect = "blastExplosion".into(); bullet.base.despawn_effect = "hitBulletColor".into();
            weapon.bullet = combat.register_basic(bullet); unit.weapons.push(weapon);
        }
        unit
    }

    fn antumbra(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::ANTUMBRA, "antumbra");
        unit.constructor = UnitEntityKind::Unit;
        unit.speed = 0.8; unit.accel = 0.04; unit.drag = 0.04; unit.rotate_speed = 1.9;
        unit.flying = true; unit.low_altitude = true; unit.health = 7200.0; unit.armor = 17.0;
        unit.engine_offset = 21.0; unit.engine_size = 5.3; unit.hit_size = 46.0;
        unit.target_flags = vec![Some(BlockFlag::Generator), Some(BlockFlag::Core), None]; unit.loop_sound = "loopHover".into();
        let mut missile = MissileBulletType::new(2.7, 18.0);
        missile.basic.width = 8.0; missile.basic.height = 8.0; missile.basic.shrink_y = 0.0;
        missile.basic.base.drag = -0.01; missile.basic.base.splash_damage_radius = 20.0; missile.basic.base.splash_damage = 37.0;
        missile.basic.base.ammo_multiplier = 4.0; missile.basic.base.lifetime = 50.0;
        missile.basic.base.hit_effect = "blastExplosion".into(); missile.basic.base.despawn_effect = "blastExplosion".into();
        missile.basic.base.status = registry.id(ContentType::Status, "blasted").expect("status effects load before units"); missile.basic.base.status_duration = 60.0;
        let missile_id = combat.register_missile(missile);
        for (y, reload) in [(8.0, 20.0), (-8.0, 35.0)] {
            let mut weapon = Weapon::new("missiles-mount");
            weapon.y = y; weapon.x = 17.0; weapon.reload = reload; weapon.eject_effect = "casing1".into();
            weapon.rotate_speed = 8.0; weapon.bullet = missile_id; weapon.shoot_sound = "shootMissile".into();
            weapon.rotate = true; weapon.shadow = 6.0; unit.weapons.push(weapon);
        }
        let mut weapon = Weapon::new("large-bullet-mount");
        weapon.y = 2.0; weapon.x = 10.0; weapon.shoot_y = 10.0; weapon.reload = 12.0; weapon.shake = 1.0;
        weapon.rotate_speed = 2.0; weapon.eject_effect = "casing1".into(); weapon.shoot_sound = "shootSpectre".into();
        weapon.rotate = true; weapon.shadow = 8.0;
        let mut bullet = BasicBulletType::new(7.0, 55.0);
        bullet.width = 12.0; bullet.height = 18.0; bullet.base.lifetime = 25.0; bullet.base.shoot_effect = "shootBig".into();
        weapon.bullet = combat.register_basic(bullet); unit.weapons.push(weapon);
        unit
    }

    fn bryde(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
        let mut unit = UnitType::new(Self::BRYDE, "bryde");
        unit.constructor = UnitEntityKind::WaterMove;
        unit.health = 910.0; unit.speed = 0.85; unit.accel = 0.2; unit.rotate_speed = 1.8;
        unit.drag = 0.17; unit.hit_size = 20.0; unit.armor = 7.0; unit.face_target = false;
        unit.move_sound_volume = 0.7; unit.move_sound_pitch_min = 0.77; unit.move_sound_pitch_max = 0.77; unit.move_sound = "shipMove".into();
        unit.trail_length = 22; unit.wave_trail_x = 7.0; unit.wave_trail_y = -9.0; unit.trail_scl = 1.5;
        unit.abilities.push(Ability::ShieldRegenField(ShieldRegenFieldAbility::new(20.0, 40.0, 60.0 * 4.0, 60.0)));
        let mut weapon = Weapon::new("large-artillery");
        weapon.reload = 65.0; weapon.mirror = false; weapon.x = 0.0; weapon.y = -3.5; weapon.rotate_speed = 1.7;
        weapon.rotate = true; weapon.shoot_y = 7.0; weapon.shake = 5.0; weapon.recoil = 4.0; weapon.shadow = 12.0;
        weapon.inaccuracy = 3.0; weapon.eject_effect = "casing3".into(); weapon.shoot_sound = "shootArtillery".into();
        let mut bullet = ArtilleryBulletType::new(3.2, 15.0);
        bullet.trail_mult = 0.8; bullet.basic.base.hit_effect = "massiveExplosion".into(); bullet.basic.base.knockback = 1.5;
        bullet.basic.base.lifetime = 84.0; bullet.basic.height = 15.5; bullet.basic.width = 15.0; bullet.basic.base.collides_tiles = false;
        bullet.basic.base.splash_damage_radius = 40.0; bullet.basic.base.splash_damage = 70.0;
        bullet.basic.back_color = Pal::MISSILE_YELLOW_BACK; bullet.basic.front_color = Pal::MISSILE_YELLOW;
        bullet.basic.base.trail_effect = "artilleryTrail".into(); bullet.trail_size = 6.0; bullet.basic.base.hit_shake = 4.0;
        bullet.basic.base.shoot_effect = "shootBig2".into(); bullet.basic.base.status = registry.id(ContentType::Status, "blasted").expect("status effects load before units");
        bullet.basic.base.status_duration = 60.0;
        weapon.bullet = combat.register_artillery(bullet); unit.weapons.push(weapon);
        let mut weapon = Weapon::new("missiles-mount");
        weapon.reload = 20.0; weapon.x = 8.5; weapon.y = -9.0; weapon.shadow = 6.0; weapon.rotate_speed = 4.0; weapon.rotate = true;
        weapon.shoot = Pattern::Single(ShootPattern { shots: 2, shot_delay: 3.0, ..ShootPattern::default() });
        weapon.inaccuracy = 5.0; weapon.velocity_rnd = 0.1; weapon.shoot_sound = "shootMissileShort".into(); weapon.eject_effect = "none".into();
        let mut bullet = MissileBulletType::new(2.7, 12.0);
        bullet.basic.width = 8.0; bullet.basic.height = 8.0; bullet.basic.shrink_y = 0.0; bullet.basic.base.drag = -0.003;
        bullet.basic.base.homing_range = 60.0; bullet.basic.base.keep_velocity = false;
        bullet.basic.base.splash_damage_radius = 25.0; bullet.basic.base.splash_damage = 10.0; bullet.basic.base.lifetime = 70.0;
        bullet.basic.base.trail_color = Color::GRAY; bullet.basic.back_color = Pal::BULLET_YELLOW_BACK; bullet.basic.front_color = Pal::BULLET_YELLOW;
        bullet.basic.base.hit_effect = "blastExplosion".into(); bullet.basic.base.despawn_effect = "blastExplosion".into();
        bullet.basic.base.weave_scale = 8.0; bullet.basic.base.weave_mag = 1.0;
        weapon.bullet = combat.register_missile(bullet); unit.weapons.push(weapon);
        unit
    }
}
