// Source: core/src/mindustry/{Vars,core/GameState,core/World}.java
//! Scoped access to the game currently calling the JVM. Java receives the
//! same entity handles as Events, commands and Player.unit().
use crate::{BuildingRef, JavaHost, PlayerRef, TileRef};
use jni::{
    JNIEnv, NativeMethod,
    errors::{Error, Result},
    objects::{GlobalRef, JClass, JObject},
    sys::{jboolean, jobject},
};
use std::{cell::Cell, ffi::c_void, ptr};

pub enum GameField<'a> {
    Bool(bool),
    Int(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Text(&'a str),
    Team(i32),
    Planet(i16),
    State(&'static str),
}

pub enum WorldQuery {
    Solid,
    Passable,
    WallSolid,
    WallSolidFull,
    Accessible,
}

pub struct GameView<'a> {
    pub new_state: bool,
    pub new_map: bool,
    pub state: &'a [(&'static str, GameField<'a>)],
    pub map: &'a [(&'static str, GameField<'a>)],
    pub rules: &'a [(&'static str, GameField<'a>)],
    pub world: &'a [(&'static str, GameField<'a>)],
    pub player: Option<PlayerRef>,
    pub tile: &'a dyn Fn(i32, i32) -> Option<(TileRef, Option<BuildingRef>)>,
    pub query: &'a dyn Fn(WorldQuery, i32, i32) -> bool,
}

struct Active<'a> {
    host: &'a JavaHost,
    view: &'a GameView<'a>,
}

thread_local! {
    static CURRENT: Cell<*const ()> = const { Cell::new(ptr::null()) };
}

struct Restore(*const ());
impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

impl JavaHost {
    pub fn with_game_view<T>(
        &self,
        view: &GameView<'_>,
        callback: impl FnOnce() -> std::result::Result<T, String>,
    ) -> std::result::Result<T, String> {
        self.vm
            .call(|env| self.refresh(env, view))
            .map_err(|e| e.to_string())?;
        let active = Active { host: self, view };
        let _restore = Restore(CURRENT.replace(ptr::from_ref(&active).cast()));
        callback()
    }

    fn refresh(&self, env: &mut JNIEnv, view: &GameView<'_>) -> Result<()> {
        let vars = self.api_class(env, "mindustry.Vars")?;
        if view.new_state {
            let class = self.api_class(env, "mindustry.core.GameState")?;
            let object = env.new_object(&class, "()V", &[])?;
            env.set_static_field(
                &vars,
                (&vars, "state", "Lmindustry/core/GameState;"),
                (&object).into(),
            )?;
        }
        let state = env
            .get_static_field(&vars, "state", "Lmindustry/core/GameState;")?
            .l()?;
        let world = env
            .get_static_field(&vars, "world", "Lmindustry/core/World;")?
            .l()?;
        let rules = env
            .get_field(&state, "rules", "Lmindustry/game/Rules;")?
            .l()?;
        if view.new_map {
            let class = self.api_class(env, "mindustry.maps.Map")?;
            let object = env.new_object(&class, "()V", &[])?;
            env.set_field(&state, "map", "Lmindustry/maps/Map;", (&object).into())?;
        }
        let map = env.get_field(&state, "map", "Lmindustry/maps/Map;")?.l()?;
        self.fields(env, &state, view.state)?;
        self.fields(env, &rules, view.rules)?;
        self.fields(env, &world, view.world)?;
        self.fields(env, &map, view.map)?;
        let player = view
            .player
            .as_ref()
            .map(|data| self.player(env, data))
            .transpose()?;
        let null = JObject::null();
        env.set_static_field(
            &vars,
            (&vars, "player", "Lmindustry/gen/Player;"),
            player.as_ref().map_or(&null, GlobalRef::as_obj).into(),
        )
    }

    fn fields(
        &self,
        env: &mut JNIEnv,
        object: &JObject,
        fields: &[(&str, GameField<'_>)],
    ) -> Result<()> {
        use GameField::*;
        for &(key, ref value) in fields {
            match value {
                Bool(v) => env.set_field(object, key, "Z", (*v).into())?,
                Int(v) => env.set_field(object, key, "I", (*v).into())?,
                Float(v) => env.set_field(object, key, "F", (*v).into())?,
                Long(v) => env.set_field(object, key, "J", (*v).into())?,
                Double(v) => env.set_field(object, key, "D", (*v).into())?,
                Text(v) => {
                    let text = env.new_string(*v)?;
                    env.set_field(object, key, "Ljava/lang/String;", (&text).into())?;
                }
                Team(id) => {
                    let team = self.team(env, *id)?;
                    env.set_field(object, key, "Lmindustry/game/Team;", team.as_obj().into())?;
                }
                Planet(id) => {
                    let planet = self.content_refs.borrow().lookup(13, *id);
                    let null = JObject::null();
                    env.set_field(
                        object,
                        key,
                        "Lmindustry/type/Planet;",
                        planet.as_ref().map_or(&null, GlobalRef::as_obj).into(),
                    )?;
                }
                State(name) => {
                    let class = self.api_class(env, "mindustry.core.GameState$State")?;
                    let sig = "Lmindustry/core/GameState$State;";
                    let state = env.get_static_field(&class, *name, sig)?.l()?;
                    env.set_field(object, key, sig, (&state).into())?;
                }
            }
        }
        Ok(())
    }
}

fn current<T: Default>(
    env: &mut JNIEnv,
    read: impl FnOnce(&mut JNIEnv, &Active<'_>) -> Result<T>,
) -> T {
    let active = CURRENT.get();
    if active.is_null() {
        let _ = env.throw_new(
            "java/lang/IllegalStateException",
            "No native game callback on this thread",
        );
        return T::default();
    }
    // SAFETY: with_game_view lends an immutable stack view on this thread.
    // Restore removes it before returning, including nested callbacks and unwind.
    let active = unsafe { &*active.cast::<Active<'_>>() };
    match read(env, active) {
        Ok(value) => value,
        Err(Error::JavaException) => T::default(),
        Err(error) => {
            let _ = env.throw_new("java/lang/IllegalStateException", error.to_string());
            T::default()
        }
    }
}

extern "system" fn tile(mut env: JNIEnv, _: JClass, x: i32, y: i32) -> jobject {
    current(&mut env, |env, active| {
        let Some((tile, building)) = (active.view.tile)(x, y) else {
            return Ok(ptr::null_mut());
        };
        let receiver = active.host.tile(env, &tile, building.as_ref())?;
        Ok(env.new_local_ref(receiver)?.into_raw())
    })
}

extern "system" fn query(mut env: JNIEnv, _: JClass, kind: i32, x: i32, y: i32) -> jboolean {
    current(&mut env, |env, active| {
        let query = match kind {
            0 => WorldQuery::Solid,
            1 => WorldQuery::Passable,
            2 => WorldQuery::WallSolid,
            3 => WorldQuery::WallSolidFull,
            4 => WorldQuery::Accessible,
            _ => {
                env.throw_new("java/lang/IllegalArgumentException", "Unknown world query")?;
                return Err(Error::JavaException);
            }
        };
        Ok((active.view.query)(query, x, y) as jboolean)
    })
}

pub(crate) fn bind(env: &mut JNIEnv, class: &GlobalRef) -> Result<()> {
    let methods = [
        ("tile", "(II)Lmindustry/world/Tile;", tile as *mut c_void),
        ("worldQuery", "(III)Z", query as *mut c_void),
    ]
    .map(|(name, sig, fn_ptr)| NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr,
    });
    env.register_native_methods(class, &methods)
}
