// Source: core/src/mindustry/game/Team.java
// Source: core/src/mindustry/entities/comp/{UnitComp,HealthComp,ShieldComp}.java
//! JNI receivers use the native allocation token, not the network ID. Weak
//! references let an unretained event object be collected between callbacks.
mod events;
mod tiles;
use crate::{JavaHost, vm};
pub use events::{ConfigValue, PendingEvent, SimulationEvent};
use jni::{
    JNIEnv,
    errors::{Error, Result},
    objects::{GlobalRef, WeakRef},
};
use std::{collections::HashMap, io};
pub use tiles::{BlockRef, BuildingRef, TileRef};

pub struct TeamRef {
    pub id: i32,
    pub name: String,
    pub emoji: String,
    pub colors: [[f32; 4]; 4],
    pub ignore_unit_cap: bool,
    pub has_palette: bool,
}

#[derive(Clone, Debug)]
pub struct UnitRef {
    pub identity: u64,
    pub id: i32,
    pub class_id: std::result::Result<u8, String>,
    pub type_id: i16,
    pub type_name: String,
    pub type_health: f32,
    pub type_speed: f32,
    pub flying: bool,
    pub team: i32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub elevation: f32,
    pub hit_size: f32,
    pub health: f32,
    pub max_health: f32,
    pub armor: f32,
    pub shield: f32,
    pub ammo: f32,
    pub dead: bool,
    pub added: bool,
    pub spawned_by_core: bool,
    pub shooting: bool,
}

#[derive(Default)]
pub(super) struct Entities {
    units: HashMap<u64, WeakRef>,
    tiles: HashMap<u64, WeakRef>,
    buildings: HashMap<u64, WeakRef>,
}

impl Entities {
    pub(super) fn clear(&mut self) {
        self.units.clear();
        self.tiles.clear();
        self.buildings.clear();
    }
}

impl JavaHost {
    pub(crate) fn api_class(&self, env: &mut JNIEnv, name: &str) -> Result<GlobalRef> {
        let loader = env
            .call_method(
                &self.vm.bridge,
                "getClassLoader",
                "()Ljava/lang/ClassLoader;",
                &[],
            )?
            .l()?;
        let loader = env.auto_local(loader);
        vm::load_class(env, &loader, name)
    }

    pub(crate) fn team(&self, env: &mut JNIEnv, id: i32) -> Result<GlobalRef> {
        let class = self.api_class(env, "mindustry.game.Team")?;
        let team = env
            .call_static_method(&class, "get", "(I)Lmindustry/game/Team;", &[id.into()])?
            .l()?;
        env.new_global_ref(team)
    }

    pub fn bind_teams(&self, teams: impl IntoIterator<Item = TeamRef>) -> io::Result<()> {
        self.vm.call(|env| {
            for data in teams {
                env.with_local_frame(12, |env| -> Result<()> {
                    let team = self.team(env, data.id)?;
                    let name = env.new_string(data.name)?;
                    let emoji = env.new_string(data.emoji)?;
                    let colors = env.new_float_array(16)?;
                    env.set_float_array_region(&colors, 0, data.colors.as_flattened())?;
                    env.call_method(
                        &team,
                        "bind",
                        "(Ljava/lang/String;Ljava/lang/String;[FZZ)V",
                        &[
                            (&name).into(),
                            (&emoji).into(),
                            (&colors).into(),
                            data.ignore_unit_cap.into(),
                            data.has_palette.into(),
                        ],
                    )?
                    .v()
                })?;
            }
            Ok(())
        })
    }

    fn unit_type(&self, env: &mut JNIEnv, unit: &UnitRef) -> Result<GlobalRef> {
        if let Some(object) = self.content_refs.borrow().lookup(6, unit.type_id) {
            return Ok(object);
        }
        let class = self.api_class(env, "mindustry.type.UnitType")?;
        let name = env.new_string(&unit.type_name)?;
        let object = env.new_object(
            &class,
            "(Ljava/lang/String;S)V",
            &[(&name).into(), unit.type_id.into()],
        )?;
        env.set_field(&object, "health", "F", unit.type_health.into())?;
        env.set_field(&object, "speed", "F", unit.type_speed.into())?;
        env.set_field(&object, "flying", "Z", unit.flying.into())?;
        let object = env.new_global_ref(object)?;
        self.content_refs
            .borrow_mut()
            .bind(6, unit.type_id, object.clone());
        Ok(object)
    }

    pub(crate) fn unit(&self, env: &mut JNIEnv, data: &UnitRef) -> Result<GlobalRef> {
        let previous = self
            .entities
            .borrow()
            .units
            .get(&data.identity)
            .map(|entry| entry.upgrade_global(env))
            .transpose()?
            .flatten();
        let object = if let Some(object) = previous {
            object
        } else {
            let class_name = match data.class_id.as_ref().ok().copied() {
                Some(0) => "UnitEntityLegacyAlpha",
                Some(2) => "BlockUnitUnit",
                Some(3) => "UnitEntity",
                Some(4) => "MechUnit",
                Some(5) => "PayloadUnit",
                Some(16) => "UnitEntityLegacyMono",
                Some(17) => "MechUnitLegacyNova",
                Some(18) => "UnitEntityLegacyPoly",
                Some(19) => "MechUnitLegacyPulsar",
                Some(20) => "UnitWaterMove",
                Some(21) => "LegsUnitLegacySpiroct",
                Some(23) => "PayloadUnitLegacyQuad",
                Some(24) => "LegsUnit",
                Some(26) => "PayloadUnitLegacyOct",
                Some(29) => "LegsUnitLegacyArkyid",
                Some(30) => "UnitEntityLegacyBeta",
                Some(31) => "UnitEntityLegacyGamma",
                Some(32) => "MechUnitLegacyQuasar",
                Some(33) => "LegsUnitLegacyToxopid",
                Some(36) => "BuildingTetherPayloadUnit",
                Some(39) => "TimedKillUnit",
                Some(43) => "TankUnit",
                Some(45) => "ElevationMoveUnit",
                Some(46) => "CrawlUnit",
                Some(49) => "TargetDummyUnit",
                _ => {
                    env.throw_new(
                        "java/lang/UnsupportedOperationException",
                        format!(
                            "Unknown unit class for {}: {:?}",
                            data.type_name, data.class_id
                        ),
                    )?;
                    return Err(Error::JavaException);
                }
            };
            let class = self.api_class(env, &format!("mindustry.gen.{class_name}"))?;
            let object = env.new_object(&class, "()V", &[])?;
            let identity = env.new_weak_ref(&object)?.unwrap();
            self.entities
                .borrow_mut()
                .units
                .insert(data.identity, identity);
            env.new_global_ref(object)?
        };
        let team = self.team(env, data.team)?;
        let unit_type = self.unit_type(env, data)?;
        env.set_field(&object, "id", "I", data.id.into())?;
        env.set_field(
            &object,
            "team",
            "Lmindustry/game/Team;",
            team.as_obj().into(),
        )?;
        env.set_field(
            &object,
            "type",
            "Lmindustry/type/UnitType;",
            unit_type.as_obj().into(),
        )?;
        for (field, value) in [
            ("x", data.x),
            ("y", data.y),
            ("rotation", data.rotation),
            ("elevation", data.elevation),
            ("hitSize", data.hit_size),
            ("health", data.health),
            ("maxHealth", data.max_health),
            ("armor", data.armor),
            ("shield", data.shield),
            ("ammo", data.ammo),
        ] {
            env.set_field(&object, field, "F", value.into())?;
        }
        for (field, value) in [
            ("dead", data.dead),
            ("added", data.added),
            ("spawnedByCore", data.spawned_by_core),
            ("isShooting", data.shooting),
        ] {
            env.set_field(&object, field, "Z", value.into())?;
        }
        Ok(object)
    }
}
