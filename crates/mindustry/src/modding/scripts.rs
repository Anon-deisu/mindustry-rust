// Source: core/src/mindustry/mod/Scripts.java
use super::{
    mod_source,
    mods::{LoadedMod, ModLoadFailure, ModLoadReport, Mods},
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
    context: Context,
    errored: bool,
    current_mod: Option<String>,
}

impl Scripts {
    pub fn new() -> Result<Self, ScriptError> {
        let mut context = Context::default();
        context
            .eval(Source::from_bytes(include_str!("scripts_bootstrap.js")))
            .map_err(|error| script_error("global.js", error))?;
        Ok(Self {
            context,
            errored: false,
            current_mod: None,
        })
    }
    pub fn context(&mut self) -> &mut Context {
        &mut self.context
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
        self.context
            .register_global_builtin_callable(JsString::from(name), arity, function)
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
            &mut self.context,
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
        for loaded in mods.ordered_mods() {
            let root = loaded.root.join("scripts");
            if !root.is_dir() {
                continue;
            }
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
                let source = fs::read_to_string(&file).map_err(|e| ScriptError {
                    file: file.display().to_string(),
                    message: e.to_string(),
                })?;
                records.push(serde_json::json!({
                    "mod": loaded.name,
                    "path": file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"),
                    "file": file.to_string_lossy(), "source": source,
                }));
            }
        }
        let records = JsValue::from_json(&serde_json::Value::Array(records), &mut self.context)
            .map_err(|e| script_error("require", e))?;
        call_global(&mut self.context, "__installScriptModules", &[records])
            .map_err(|e| script_error("require", e))?;
        Ok(())
    }
    pub fn run_console(&mut self, text: &str) -> String {
        match self.eval(text, "console.js").and_then(|value| {
            call_global(&mut self.context, "__formatScriptValue", &[value])
                .and_then(|value| value.to_string(&mut self.context))
                .map(|value| value.to_std_string_escaped())
                .map_err(|e| script_error("console.js", e))
        }) {
            Ok(value) => value,
            Err(error) => error.message,
        }
    }
    pub fn eval(&mut self, script: &str, file: &str) -> Result<JsValue, ScriptError> {
        self.context
            .eval(Source::from_bytes(script).with_path(Path::new(file)))
            .map_err(|error| script_error(file, error))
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
            &mut self.context,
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
            &mut self.context,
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
        // Mods.loadScripts returns immediately when skipModCode is enabled;
        // keep script execution behind the same switch as Java mod entrypoints.
        if mods.skip_mod_code() {
            return Ok(ModLoadReport::default());
        }
        self.install_modules(mods)?;
        let mut report = ModLoadReport::default();
        for loaded in mods.ordered_mods() {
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
    pub fn take_logs(&mut self) -> Result<Vec<ScriptLog>, ScriptError> {
        let value = call_global(&mut self.context, "__takeScriptLogs", &[])
            .and_then(|value| value.to_json(&mut self.context))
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
        let function = object.get(JsString::from(method), &mut self.context)?;
        function
            .as_callable()
            .ok_or_else(|| {
                boa_engine::JsNativeError::typ()
                    .with_message(format!("Method '{method}' is not callable"))
            })?
            .call(&object.clone().into(), arguments, &mut self.context)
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
