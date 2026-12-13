// Source: core/src/mindustry/mod/Scripts.java
use super::{
    mod_source,
    mods::{LoadedMod, ModLoadFailure, ModLoadReport, Mods},
    script_host::{self, HostRuntime, HostValue, ScriptEngine},
};
use boa_engine::{Context, JsError, JsObject, JsResult, JsString, JsValue, NativeFunction, Source};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Clone, Deserialize)]
pub struct ScriptLog {
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ScriptError {
    pub file: String,
    pub message: String,
}
impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}
impl std::error::Error for ScriptError {}

/// Boa executes ECMAScript; native types are installed explicitly. This is not
/// a JVM or a Rhino Java reflection/bytecode compatibility layer.
pub struct Scripts {
    context: ScriptEngine,
    errored: bool,
    current_mod: Option<String>,
}

impl Scripts {
    pub fn new() -> Result<Self, ScriptError> {
        let mut context = Context::default();
        context
            .eval(Source::from_bytes(include_str!("scripts_bootstrap.js")))
            .and_then(|_| context.eval(Source::from_bytes(super::console_content_host::BLOCK_IMPORTS)))
            .and_then(|_| context.eval(Source::from_bytes(super::console_host::TIME_STATE_IMPORTS)))
            .map_err(|error| script_error("global.js", error))?;
        let aliases = boa_engine::object::builtins::JsArray::from_iter(
            super::console_event_objects::CLASS_NAMES.iter().copied()
                .chain(["TileFloorChangeEvent", "TileOverlayChangeEvent"])
                .map(|name| JsValue::from(JsString::from(name))),
            &mut context,
        );
        call_global(&mut context, "__importEventTypes", &[aliases.into()])
            .map_err(|error| script_error("global.js", error))?;
        let mut scripts = Self {
            context: ScriptEngine::new(context),
            errored: false,
            current_mod: None,
        };
        for (name, arity, function) in script_host::functions() {
            scripts
                .register_function(name, arity, function)
                .map_err(|error| script_error("native-host", error))?;
        }
        Ok(scripts)
    }
    pub fn context(&mut self) -> std::cell::RefMut<'_, Context> {
        self.context.borrow_mut()
    }
    pub fn engine(&self) -> ScriptEngine {
        self.context.clone()
    }
    pub fn has_errored(&self) -> bool {
        self.errored
    }
    pub fn current_mod(&self) -> Option<&str> {
        self.current_mod.as_deref()
    }
    pub fn register_function(
        &mut self,
        name: &str,
        arity: usize,
        function: NativeFunction,
    ) -> JsResult<()> {
        self.context.borrow_mut().register_global_builtin_callable(
            JsString::from(name),
            arity,
            function,
        )
    }
    /// The constructor must return the binding's real native object. Calls to
    /// overridden methods enter through JavaAdapter::call on that same object.
    pub fn register_class(
        &mut self,
        java_name: &str,
        constructor: JsObject,
        adaptable: bool,
    ) -> JsResult<JsObject> {
        let value = call_global(
            &mut self.context.borrow_mut(),
            "__registerHostClass",
            &[
                JsString::from(java_name).into(),
                constructor.into(),
                adaptable.into(),
            ],
        )?;
        Ok(value.as_object().unwrap().clone())
    }
    pub fn install_modules(&mut self, mods: &Mods) -> Result<(), ScriptError> {
        let mut records = Vec::new();
        // Installing an empty index also clears cached require() exports
        // when skipModCode is active in an existing script context.
        for loaded in mods.script_mods() {
            let root = loaded.root.join("scripts");
            for file in mod_source::files_recursive(&root).map_err(|e| ScriptError {
                file: root.display().to_string(),
                message: e.to_string(),
            })? {
                if !file
                    .extension()
                    .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("js"))
                {
                    continue;
                }
                // Java requires a module only when requested. Keep a read error
                // local to its require() so unrelated entry points can run.
                let (source, read_error) = match fs::read_to_string(&file) {
                    Ok(source) => (Some(source), None),
                    Err(error) => (None, Some(error.to_string())),
                };
                records.push(serde_json::json!({
                    "mod": loaded.name,
                    "path": file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"),
                    "file": file.to_string_lossy(), "source": source, "readError": read_error,
                }));
            }
        }
        let records = JsValue::from_json(
            &serde_json::Value::Array(records),
            &mut self.context.borrow_mut(),
        )
        .map_err(|e| script_error("require", e))?;
        call_global(
            &mut self.context.borrow_mut(),
            "__installScriptModules",
            &[records],
        )
        .map_err(|e| script_error("require", e))?;
        Ok(())
    }
    pub fn run_console(&mut self, text: &str) -> String {
        match self.eval(text, "console.js").and_then(|value| {
            let mut context = self.context.borrow_mut();
            let result = call_global(&mut context, "__formatScriptValue", &[value])
                .and_then(|value| value.to_string(&mut context))
                .map(|value| value.to_std_string_escaped())
                .map_err(|e| script_error("console.js", e));
            context.clear_kept_objects();
            result
        }) {
            Ok(value) => value,
            Err(error) => error.message,
        }
    }
    /// ConsoleFragment.injectConsoleVariables, evaluated in the same persistent
    /// realm as the command. Nullable native results remain JS null.
    pub fn run_console_with_runtime(
        &mut self,
        text: &str,
        runtime: &mut dyn HostRuntime,
    ) -> String {
        const INJECT: &str = concat!(
            "var unit = Vars.player.unit();",
            "var player = Vars.player;",
            "var team = Vars.player.team();",
            "var core = Vars.player.core();",
            "var items = Vars.player.team().items();",
            "var build = Vars.world.buildWorld(Core.input.mouseWorldX(), Core.input.mouseWorldY());",
            "var cursor = Vars.world.tileWorld(Core.input.mouseWorldX(), Core.input.mouseWorldY());",
            "var cursorUnit = Units.closestEnemy(null, Core.input.mouseWorldX(), Core.input.mouseWorldY(), 70, u => true);\n",
        );
        script_host::with_runtime(runtime, || self.run_console(&format!("{INJECT}{text}")))
    }
    /// ServerControl's `js` command runs raw source, without the graphical
    /// ConsoleFragment's local-player and mouse-variable injection.
    pub fn run_console_source_with_runtime(
        &mut self,
        text: &str,
        runtime: &mut dyn HostRuntime,
    ) -> String {
        script_host::with_runtime(runtime, || self.run_console(text))
    }
    pub fn eval_with_runtime(
        &mut self,
        script: &str,
        file: &str,
        runtime: &mut dyn HostRuntime,
    ) -> Result<JsValue, ScriptError> {
        script_host::with_runtime(runtime, || self.eval(script, file))
    }
    /// Delayed native listeners re-enter the owning Scripts instance with the
    /// event's current runtime; neither callback nor receiver stores a borrow.
    pub fn dispatch_event_with_runtime(
        &mut self,
        callback: u64,
        payload: HostValue,
        runtime: &mut dyn HostRuntime,
    ) -> Result<(), ScriptError> {
        self.context.dispatch(callback, payload, runtime)
    }
    /// A native listener owns this ID until it unregisters. The JS callback is
    /// traced by this realm's registry, not captured in a Rust opaque closure.
    pub fn register_event_callback(&mut self, callback: JsObject, method: &str) -> JsResult<u64> {
        call_global(
            &mut self.context.borrow_mut(),
            "__registerHostCallback",
            &[callback.into(), JsString::from(method).into()],
        )
        .map(|value| value.as_number().unwrap() as u64)
    }
    pub fn release_event_callback(&mut self, callback: u64) -> JsResult<bool> {
        call_global(
            &mut self.context.borrow_mut(),
            "__releaseHostCallback",
            &[JsValue::from(callback as f64)],
        )
        .map(|value| value.as_boolean().unwrap())
    }
    pub fn call_with_runtime(
        &mut self,
        object: &JsObject,
        method: &str,
        arguments: &[JsValue],
        runtime: &mut dyn HostRuntime,
    ) -> JsResult<JsValue> {
        script_host::with_runtime(runtime, || self.call(object, method, arguments))
    }
    pub fn eval(&mut self, script: &str, file: &str) -> Result<JsValue, ScriptError> {
        let mut context = self.context.borrow_mut();
        self.context
            .collect_retired_callbacks(&mut context)
            .map_err(|error| script_error(file, error))?;
        call_global(&mut context, "__sweepNativeReceivers", &[])
            .map_err(|error| script_error(file, error))?;
        let result = context
            .eval(Source::from_bytes(script).with_path(Path::new(file)))
            .map_err(|error| script_error(file, error));
        context.clear_kept_objects();
        result
    }
    pub fn run(&mut self, loaded: &LoadedMod, file: &Path) -> Result<(), ScriptError> {
        let source = fs::read_to_string(file).map_err(|e| ScriptError {
            file: file.display().to_string(),
            message: e.to_string(),
        })?;
        let filename = format!(
            "{}/{}",
            loaded.name,
            file.file_name().unwrap().to_string_lossy()
        );
        call_global(
            &mut self.context.borrow_mut(),
            "__scriptContext",
            &[
                JsString::from(loaded.name.as_str()).into(),
                JsString::from(filename.as_str()).into(),
            ],
        )
        .map_err(|e| script_error(&filename, e))?;
        self.current_mod = Some(loaded.name.clone());
        let result = self
            .eval(
                &format!("(function(){{'use strict';\n{source}\n}})();"),
                &filename,
            )
            .map(|_| ());
        self.current_mod = None;
        call_global(
            &mut self.context.borrow_mut(),
            "__scriptContext",
            &[JsValue::null(), JsValue::null()],
        )
        .map_err(|e| script_error(&filename, e))?;
        if result.is_err() {
            self.errored = true;
        }
        result
    }
    pub fn load_mods(&mut self, mods: &Mods) -> Result<ModLoadReport, ScriptError> {
        self.install_modules(mods)?;
        let mut report = ModLoadReport::default();
        for loaded in mods.script_mods() {
            match loaded.main_script() {
                Ok(Some(file)) => {
                    if let Err(error) = self.run(loaded, &file) {
                        report.failures.push(ModLoadFailure {
                            file,
                            message: error.message,
                        });
                    }
                }
                Ok(None) => {}
                Err(error) => report.failures.push(ModLoadFailure {
                    file: loaded.root.join("scripts"),
                    message: error.to_string(),
                }),
            }
        }
        Ok(report)
    }
    pub fn run_with_runtime(
        &mut self,
        loaded: &LoadedMod,
        file: &Path,
        runtime: &mut dyn HostRuntime,
    ) -> Result<(), ScriptError> {
        script_host::with_runtime(runtime, || self.run(loaded, file))
    }
    pub fn load_mods_with_runtime(
        &mut self,
        mods: &Mods,
        runtime: &mut dyn HostRuntime,
    ) -> Result<ModLoadReport, ScriptError> {
        script_host::with_runtime(runtime, || self.load_mods(mods))
    }
    pub fn take_logs(&mut self) -> Result<Vec<ScriptLog>, ScriptError> {
        let mut context = self.context.borrow_mut();
        let value = call_global(&mut context, "__takeScriptLogs", &[])
            .and_then(|value| value.to_json(&mut context))
            .map_err(|e| script_error("log", e))?;
        serde_json::from_value(value).map_err(|e| ScriptError {
            file: "log".into(),
            message: e.to_string(),
        })
    }
    pub fn call(
        &mut self,
        object: &JsObject,
        method: &str,
        arguments: &[JsValue],
    ) -> JsResult<JsValue> {
        let mut context = self.context.borrow_mut();
        self.context.collect_retired_callbacks(&mut context)?;
        let function = object.get(JsString::from(method), &mut context)?;
        let result = function
            .as_callable()
            .ok_or_else(|| {
                boa_engine::JsNativeError::typ()
                    .with_message(format!("Method '{method}' is not callable"))
            })?
            .call(&object.clone().into(), arguments, &mut context);
        context.clear_kept_objects();
        result
    }
}

pub(crate) fn call_global(
    context: &mut Context,
    name: &str,
    arguments: &[JsValue],
) -> JsResult<JsValue> {
    let function = context.global_object().get(JsString::from(name), context)?;
    function
        .as_callable()
        .ok_or_else(|| {
            boa_engine::JsNativeError::typ()
                .with_message(format!("Global '{name}' is not callable"))
        })?
        .call(&JsValue::undefined(), arguments, context)
}
fn script_error(file: &str, error: JsError) -> ScriptError {
    ScriptError {
        file: file.into(),
        message: error.to_string(),
    }
}
