// Source: core/src/mindustry/game/EventType.java
// Source: core/src/mindustry/io/TypeIO.java
use super::{BlockRef, BuildingRef, TileRef, UnitRef};
use crate::{
    HostAction, JavaHost,
    callbacks::{Listener, enter},
};
use jni::{
    JNIEnv,
    errors::{Error, Result},
    objects::{GlobalRef, JObject},
};
use std::io;

/// Event snapshots are assembled by the native simulation while it still owns
/// the detached entity borrows. Java references are interned by allocation.
pub enum SimulationEvent {
    Marker,
    GameOver(i32),
    Unit(UnitRef),
    Create {
        unit: UnitRef,
        spawner: Option<BuildingRef>,
        owner: Option<UnitRef>,
    },
    Built {
        tile: TileRef,
        building: Option<BuildingRef>,
        unit: Option<UnitRef>,
        team: i32,
        breaking: bool,
        config: ConfigValue,
    },
}

pub enum ConfigValue {
    Null,
    Integer(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Boolean(bool),
    Character(u16),
    Text(Vec<u16>),
    Content(i32, i16),
    Block(BlockRef),
    Unit(Box<UnitRef>),
    Building(Box<BuildingRef>),
    Team(i32),
    Bytes(Vec<u8>),
    Integers(Vec<i32>),
    Booleans(Vec<u8>),
    Point(i32, i32),
    Vector(f32, f32),
    Array(&'static str, Vec<ConfigValue>),
}

/// Mod constructors and loadContent run before Logic registers its listeners.
/// Mod.init subscribers run afterward. Both receive one shared Java event.
pub struct PendingEvent {
    listeners: Vec<Listener>,
    event: GlobalRef,
}

impl JavaHost {
    pub fn prepare_simulation(
        &self,
        name: &str,
        event: impl FnOnce() -> io::Result<SimulationEvent>,
    ) -> io::Result<Option<PendingEvent>> {
        let key = format!("mindustry.game.EventType${name}");
        let listeners = self
            .registry
            .borrow()
            .listeners
            .iter()
            .filter(|entry| entry.name.as_deref() == Some(key.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        let Some(first) = listeners.first() else {
            return Ok(None);
        };
        let payload = event()?;
        let key = first.key.clone();
        self.vm.call(|env| {
            let object = self.simulation_event(env, &key, &payload)?;
            let event = env.new_global_ref(object)?;
            Ok(Some(PendingEvent { listeners, event }))
        })
    }

    pub fn fire_simulation(
        &self,
        event: &PendingEvent,
        before_native: bool,
    ) -> io::Result<Vec<HostAction>> {
        self.vm.call(|env| {
            let mut result = Vec::new();
            for listener in event
                .listeners
                .iter()
                .filter(|entry| entry.before_native == before_native)
            {
                let (_, actions, _) = enter(&self.registry, listener.owner, || {
                    listener.call(env, event.event.as_obj())
                })?;
                result.extend(actions);
            }
            Ok(result)
        })
    }

    pub(crate) fn simulation_event<'e>(
        &self,
        env: &mut JNIEnv<'e>,
        class: &GlobalRef,
        event: &SimulationEvent,
    ) -> Result<JObject<'e>> {
        let null = JObject::null();
        match event {
            SimulationEvent::Marker => env.new_object(class, "()V", &[]),
            SimulationEvent::GameOver(id) => {
                let team = self.team(env, *id)?;
                env.new_object(class, "(Lmindustry/game/Team;)V", &[team.as_obj().into()])
            }
            SimulationEvent::Unit(unit) => {
                let unit = self.unit(env, unit)?;
                env.new_object(class, "(Lmindustry/gen/Unit;)V", &[unit.as_obj().into()])
            }
            SimulationEvent::Create {
                unit,
                spawner,
                owner,
            } => {
                let unit = self.unit(env, unit)?;
                let spawner = spawner
                    .as_ref()
                    .map(|data| self.building(env, data))
                    .transpose()?;
                let owner = owner
                    .as_ref()
                    .map(|data| self.unit(env, data))
                    .transpose()?;
                env.new_object(
                    class,
                    "(Lmindustry/gen/Unit;Lmindustry/gen/Building;Lmindustry/gen/Unit;)V",
                    &[
                        unit.as_obj().into(),
                        spawner.as_ref().map_or(&null, GlobalRef::as_obj).into(),
                        owner.as_ref().map_or(&null, GlobalRef::as_obj).into(),
                    ],
                )
            }
            SimulationEvent::Built {
                tile,
                building,
                unit,
                team,
                breaking,
                config,
            } => {
                let tile = self.tile(env, tile, building.as_ref())?;
                let unit = unit.as_ref().map(|data| self.unit(env, data)).transpose()?;
                let team = self.team(env, *team)?;
                let config = self.config_object(env, config)?;
                env.new_object(class, "(Lmindustry/world/Tile;Lmindustry/gen/Unit;Lmindustry/game/Team;ZLjava/lang/Object;)V",
                    &[tile.as_obj().into(), unit.as_ref().map_or(&null, GlobalRef::as_obj).into(),
                    team.as_obj().into(), (*breaking).into(), (&config).into()])
            }
        }
    }

    fn config_object<'e>(&self, env: &mut JNIEnv<'e>, config: &ConfigValue) -> Result<JObject<'e>> {
        use ConfigValue::*;
        match config {
            Null => Ok(JObject::null()),
            Integer(v) => env
                .call_static_method(
                    "java/lang/Integer",
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    &[(*v).into()],
                )?
                .l(),
            Long(v) => env
                .call_static_method(
                    "java/lang/Long",
                    "valueOf",
                    "(J)Ljava/lang/Long;",
                    &[(*v).into()],
                )?
                .l(),
            Float(v) => env
                .call_static_method(
                    "java/lang/Float",
                    "valueOf",
                    "(F)Ljava/lang/Float;",
                    &[(*v).into()],
                )?
                .l(),
            Double(v) => env
                .call_static_method(
                    "java/lang/Double",
                    "valueOf",
                    "(D)Ljava/lang/Double;",
                    &[(*v).into()],
                )?
                .l(),
            Boolean(v) => env
                .call_static_method(
                    "java/lang/Boolean",
                    "valueOf",
                    "(Z)Ljava/lang/Boolean;",
                    &[(*v).into()],
                )?
                .l(),
            Character(ch) => env
                .call_static_method(
                    "java/lang/Character",
                    "valueOf",
                    "(C)Ljava/lang/Character;",
                    &[jni::objects::JValue::Char(*ch)],
                )?
                .l(),
            Text(text) => {
                let chars = env.new_char_array(text.len() as i32)?;
                env.set_char_array_region(&chars, 0, text)?;
                env.new_object("java/lang/String", "([C)V", &[(&chars).into()])
            }
            Content(kind, id) => {
                let Some(object) = self.content_refs.borrow().lookup(*kind, *id) else {
                    env.throw_new(
                        "java/lang/IllegalStateException",
                        format!("Unbound content {kind}:{id}"),
                    )?;
                    return Err(Error::JavaException);
                };
                env.new_local_ref(&object)
            }
            Block(data) => {
                let value = self.block(env, data)?;
                env.new_local_ref(&value)
            }
            Unit(data) => {
                let value = self.unit(env, data)?;
                env.new_local_ref(&value)
            }
            Building(data) => {
                let value = self.building(env, data)?;
                env.new_local_ref(&value)
            }
            Team(id) => {
                let value = self.team(env, *id)?;
                env.new_local_ref(&value)
            }
            Bytes(data) => Ok(env.byte_array_from_slice(data)?.into()),
            Integers(data) => {
                let array = env.new_int_array(data.len() as i32)?;
                env.set_int_array_region(&array, 0, data)?;
                Ok(array.into())
            }
            Booleans(data) => {
                let array = env.new_boolean_array(data.len() as i32)?;
                env.set_boolean_array_region(&array, 0, data)?;
                Ok(array.into())
            }
            Point(x, y) => {
                let class = self.api_class(env, "arc.math.geom.Point2")?;
                env.new_object(&class, "(II)V", &[(*x).into(), (*y).into()])
            }
            Vector(x, y) => {
                let class = self.api_class(env, "arc.math.geom.Vec2")?;
                env.new_object(&class, "(FF)V", &[(*x).into(), (*y).into()])
            }
            Array(class_name, values) => {
                let class = self.api_class(env, class_name)?;
                let array = env.new_object_array(values.len() as i32, &class, JObject::null())?;
                for (i, item) in values.iter().enumerate() {
                    env.with_local_frame(32, |env| -> Result<()> {
                        let object = self.config_object(env, item)?;
                        env.set_object_array_element(&array, i as i32, &object)
                    })?;
                }
                Ok(array.into())
            }
        }
    }
}
