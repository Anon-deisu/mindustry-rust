// Source: core/src/mindustry/mod/Scripts.java
use super::{
    mod_source,
    mods::{LoadedMod, ModLoadFailure, ModLoadReport, Mods},
    script_host::{self, HostEventHub, HostRuntime},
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
    global_loaded: bool,
    current_mod: Option<String>,
    event_hub: HostEventHub,
}

impl Scripts {
    pub fn new() -> Result<Self, ScriptError> {
        let mut context = Context::default();
        context
            .eval(Source::from_bytes(include_str!("scripts_bootstrap.js")))
            .map_err(|error| script_error("scripts_bootstrap.js", error))?;
        let mut scripts = Self {
            context,
            errored: false,
            global_loaded: false,
            current_mod: None,
            event_hub: HostEventHub::default(),
        };
        for (name, arity, function) in script_host::functions() {
            scripts
                .register_function(name, arity, function)
                .map_err(|error| script_error("native-host", error))?;
        }
        Ok(scripts)
    }

    /// Desktop and headless scripts write at the call site, so changing
    /// Log.level later in the same script cannot suppress an earlier message.
    pub fn with_arc_logger() -> Result<Self, ScriptError> {
        let mut scripts = Self::new()?;
        call_global(&mut scripts.context, "__useArcLogger", &[])
            .map_err(|error| script_error("native-host", error))?;
        Ok(scripts)
    }

    /// Scripts.java loads the generated global.js once in the shared realm,
    /// before evaluating any mod. Its class aliases require the live host.
    pub fn load_global(
        &mut self,
        assets: &Path,
        runtime: &mut dyn HostRuntime,
    ) -> Result<(), ScriptError> {
        if self.global_loaded {
            return Err(ScriptError {
                file: "global.js".into(),
                message: "Global script is already loaded in this realm".into(),
            });
        }
        let result = script_host::with_runtime(runtime, || self.eval_global(assets));
        if result.is_err() {
            self.errored = true;
        } else {
            self.global_loaded = true;
        }
        result
    }
    pub fn global_loaded(&self) -> bool {
        self.global_loaded
    }
    /// UI.loadSync publishes the generated glyphs after mods.loadScripts.
    pub fn load_ui_icons(&mut self, runtime: &mut dyn HostRuntime) -> Result<(), ScriptError> {
        let result = script_host::with_runtime(runtime, || {
            call_global(&mut self.context, "__loadUiIcons", &[]).map(|_| ())
        })
        .map_err(|error| script_error("Icon.load", error));
        self.context.clear_kept_objects();
        result
    }
    fn eval_global(&mut self, assets: &Path) -> Result<(), ScriptError> {
        self.event_hub.set_icon_source(assets);
        let path = assets.join("scripts/global.js");
        let source = fs::read_to_string(&path).map_err(|error| ScriptError {
            file: path.display().to_string(),
            message: error.to_string(),
        })?;
        let source = call_global(
            &mut self.context,
            "__prepareGlobalScript",
            &[JsString::from(source).into()],
        )
        .and_then(|value| value.to_string(&mut self.context))
        .map_err(|error| script_error("global.js", error))?;
        self.eval(&source.to_std_string_escaped(), "global.js")
            .map(|_| ())
    }
    /// ServerControl's gc command collects the live server script realm.
    pub fn collect_garbage(&mut self) {
        self.context.clear_kept_objects();
        boa_engine::gc::force_collect();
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
    pub fn event_hub(&self) -> HostEventHub {
        self.event_hub.clone()
    }
    pub(crate) fn packet_handlers(&self) -> mindustry_jvm_host::PacketHandlers {
        self.event_hub.packet_handlers.borrow().clone()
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
        eval_console(&mut self.context, text)
    }
    /// Evaluates a server/desktop console command while borrowing the actual
    /// application runtime.  No detached snapshot or synthetic globals are
    /// installed: every Vars/Core lookup reaches the supplied provider.
    pub fn run_console_with_runtime(
        &mut self,
        text: &str,
        runtime: &mut dyn HostRuntime,
    ) -> String {
        script_host::with_runtime(runtime, || self.run_console(text))
    }
    pub fn load_mods_with_runtime(
        &mut self,
        mods: &Mods,
        runtime: &mut dyn HostRuntime,
    ) -> Result<ModLoadReport, ScriptError> {
        script_host::with_runtime(runtime, || self.load_mods(mods))
    }
    pub fn pump_events(&mut self, runtime: &mut dyn HostRuntime) -> Result<(), ScriptError> {
        let events = runtime.drain_events().map_err(|error| ScriptError {
            file: "event".into(),
            message: error.to_string(),
        })?;
        let result = script_host::with_runtime(runtime, || {
            self.event_hub.release_effect_callbacks(&mut self.context)?;
            self.event_hub.dispatch_audio_callbacks(&mut self.context)?;
            script_host::dispatch_events(&mut self.context, &self.event_hub, events)
        })
        .map_err(|error| script_error("event", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
    }
    /// Loading events run synchronously, between content stages rather than
    /// through the simulation queue drained on the first frame.
    pub fn dispatch_load_event(
        &mut self,
        class: &'static str,
        logic: &mut crate::core::Logic,
        registry: &crate::content::ContentRegistry,
        planets: &mut [crate::type_::Planet],
        settings: &mut crate::arc::settings::Settings,
        bundle: &crate::ui::Bundle,
        net: &mut crate::net::Net,
        server: Option<&mut crate::core::net_server::NetServer>,
        player: Option<crate::EntityId>,
        headless: bool,
        cursor: &mut usize,
    ) -> Result<(), ScriptError> {
        let mut host = script_host::GameHost::new(
            logic, registry, planets, settings, bundle, Some(net), player, headless, self.event_hub(), cursor,
        );
        host.net_server = server;
        self.dispatch_host_event(&mut host, script_host::simple_event(class))
    }
    pub fn dispatch_packet(
        &mut self,
        runtime: &mut dyn HostRuntime,
        player: Option<&crate::entities::entity_pool::EntityHandle>,
        callback: u64,
        contents: mindustry_jvm_host::ReceivedPacket<'_>,
    ) -> Result<(), ScriptError> {
        let result = script_host::with_runtime(runtime, || {
            script_host::packets::dispatch_packet(&mut self.context, player, callback, contents)
        })
        .map_err(|error| script_error("packet", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
    }
    pub fn dispatch_logic_data(
        &mut self,
        runtime: &mut script_host::GameHost<'_>,
        player: &crate::entities::entity_pool::EntityHandle,
        channel: &str,
        value: &crate::io::type_io::Object,
    ) -> Result<(), ScriptError> {
        let player = script_host::GameHost::player_value(player);
        let value = script_host::GameHost::packet_value(&runtime.logic.world, value);
        let result = script_host::with_runtime(runtime, || {
            let player = script_host::into_js(player, &mut self.context)?;
            let value = script_host::into_js(value, &mut self.context)?;
            call_global(
                &mut self.context,
                "__dispatchLogicData",
                &[player, JsString::from(channel).into(), value],
            ).map(|_| ())
        })
        .map_err(|error| script_error("logic data", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
    }
    pub fn has_pending_effect(&self) -> bool {
        self.event_hub.has_pending_effect()
    }

    pub fn draw_effect(
        &mut self,
        runtime: &mut script_host::GameHost<'_>,
        reference: &crate::entities::entity_pool::EntityHandle,
    ) -> Result<(), ScriptError> {
        let result = runtime.draw_script_effect(&mut self.context, reference)
            .map_err(|error| script_error("Effect.renderer", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
    }

    pub fn draw_background(
        &mut self,
        runtime: &mut dyn HostRuntime,
        name: &str,
    ) -> Result<(), ScriptError> {
        let Some(id) = self.event_hub.background_callback(name) else {
            return Ok(());
        };
        let result = script_host::with_runtime(runtime, || {
            call_global(&mut self.context, "__dispatchHostEvent", &[JsValue::from(id as f64)])
                .map(|_| ())
        })
        .map_err(|error| script_error("customBackground", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
    }

    pub(crate) fn dispatch_posted_runnable(
        &mut self,
        runtime: &mut dyn HostRuntime,
        id: u64,
    ) -> Result<(), ScriptError> {
        let result = script_host::with_runtime(runtime, || {
            call_global(&mut self.context, "__dispatchPostedRunnable", &[JsValue::from(id as f64)])
                .map(|_| ())
        })
        .map_err(|error| script_error("Core.app.post", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
    }

    pub fn render_trigger(
        &mut self,
        runtime: &mut dyn HostRuntime,
        trigger: crate::game::event_type::Trigger,
    ) -> Result<(), ScriptError> {
        self.dispatch_host_event(runtime, script_host::logic_event(
            &crate::core::logic::LogicEvent::Trigger(trigger),
        ))
    }

    pub fn dispatch_host_event(
        &mut self,
        runtime: &mut dyn HostRuntime,
        event: script_host::HostEvent,
    ) -> Result<(), ScriptError> {
        let result = script_host::with_runtime(runtime, || {
            script_host::dispatch_events(&mut self.context, &self.event_hub, [event])
        })
        .map_err(|error| script_error("event", error));
        self.context.clear_kept_objects();
        if result.is_err() {
            self.errored = true;
        }
        result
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
        if let Some(provider) = mods.java_provider() {
            self.event_hub.packet_handlers.replace(provider.packet_handlers());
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

pub(super) fn eval_console(context: &mut Context, text: &str) -> String {
    match context
        .eval(Source::from_bytes(text).with_path(Path::new("console.js")))
        .and_then(|value| call_global(context, "__formatScriptValue", &[value]))
        .and_then(|value| value.to_string(context))
    {
        Ok(value) => value.to_std_string_escaped(),
        Err(error) => error.to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        content::ContentRegistry,
        core::{Logic, World, logic::LogicEvent},
        game::event_type::Trigger,
        ui::Bundle,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn global_script_runs_in_the_shared_host_realm() {
        let root = std::env::temp_dir().join(format!("mindustry-global-{}", uuid::Uuid::new_v4()));
        let file = root.join("scripts/global.js");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(
            &file,
            r#""use strict";
let modName = "none"
let scriptName = "base.js"
const run = method => new java.lang.Runnable(){run: method}
const cons = method => new Cons(){get: method}
const print = value => Vars.mods.getScripts().log(modName + "/" + scriptName, value)
const Arrays = Packages.java.util.Arrays
Call = Packages.mindustry.gen.Call
importPackage(Packages.arc.graphics.g2d)
importPackage(Packages.mindustry.world.blocks.defense.turrets)
const WaveEvent = Packages.mindustry.game.EventType.WaveEvent
const Trigger = Packages.mindustry.game.EventType.Trigger
const generated = [Call === Packages.mindustry.gen.Call, WaveEvent === EventType.WaveEvent]
"#,
        )
        .unwrap();
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        let mut scripts = Scripts::new().unwrap();
        let registry = ContentRegistry::new();
        let mut settings = Settings::new();
        let bundle = Bundle::default();
        let mut cursor = 0;
        let mut host = script_host::GameHost::new(
            &mut logic,
            &registry,
            &mut [],
            &mut settings,
            &bundle,
            None,
            None,
            true,
            scripts.event_hub(),
            &mut cursor,
        );
        scripts.load_global(&root, &mut host).unwrap();
        assert!(scripts.global_loaded());
        let result = scripts.run_console_with_runtime(
            "__scriptContext('test', 'main.js');
             Events.run(Trigger.update, run(() => print('update')));
             Events.on(WaveEvent, cons(e => print('wave')));
             generated",
            &mut host,
        );
        assert_eq!(result, "[true, true]");
        host.logic.events.push(LogicEvent::Trigger(Trigger::Update));
        host.logic.events.push(LogicEvent::Wave);
        scripts.pump_events(&mut host).unwrap();
        let logs = scripts.take_logs().unwrap();
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].source, "test/main.js");
        assert_eq!(logs[0].message, "update");
        assert_eq!(logs[1].message, "wave");

        let mod_root = root.join("mods/demo");
        fs::create_dir_all(mod_root.join("scripts")).unwrap();
        fs::write(
            mod_root.join("mod.json"),
            r#"{"name":"demo","version":"1.0","minGameVersion":"149"}"#,
        )
        .unwrap();
        fs::write(
            mod_root.join("scripts/dep.js"),
            "exports.increment = func(value => value + 1);",
        )
        .unwrap();
        fs::write(
            mod_root.join("scripts/main.js"),
            r#"const dep = require("./dep");
const values = newFloats(2);
Arrays.fill(values, dep.increment.get(6));
globalThis.modResult = [Arrays.toString(values), getRealClass(WaveEvent).name];
print(modResult);
Events.on(WaveEvent, cons(event => print(getRealClass(event).name)));
"#,
        )
        .unwrap();
        let mut mods = Mods::new(root.join("mods"), root.join("mods-cache"));
        let mod_report = mods
            .load(
                host.settings,
                &super::super::mods::ModLoadOptions {
                    version: &crate::core::Version::custom(),
                    headless: true,
                    failed_to_launch: false,
                    skip_mod_code: false,
                    workshop_files: &[],
                },
            )
            .unwrap();
        assert!(mod_report.failures.is_empty(), "{mod_report:?}");
        let scripts_report = scripts.load_mods_with_runtime(&mods, &mut host).unwrap();
        assert!(scripts_report.failures.is_empty(), "{scripts_report:?}");
        assert_eq!(
            scripts.run_console_with_runtime("modResult", &mut host),
            "[[7, 7], mindustry.game.EventType.WaveEvent]"
        );
        assert_eq!(
            scripts.take_logs().unwrap()[0].message,
            "[7, 7],mindustry.game.EventType.WaveEvent"
        );
        host.logic.events.push(LogicEvent::Wave);
        scripts.pump_events(&mut host).unwrap();
        let mod_event_logs = scripts.take_logs().unwrap();
        assert_eq!(mod_event_logs.len(), 2);
        assert_eq!(mod_event_logs[0].message, "wave");
        assert_eq!(
            mod_event_logs[1].message,
            "mindustry.game.EventType.WaveEvent"
        );

        fs::write(&file, "throw new Error('asset error')").unwrap();
        let mut failed = Scripts::new().unwrap();
        let error = failed.load_global(&root, &mut host).unwrap_err();
        assert!(failed.has_errored());
        assert!(!failed.global_loaded());
        assert_eq!(error.file, "global.js");
        assert!(error.message.contains("asset error"), "{error}");
        assert!(
            failed.load_global(&root, &mut host).is_err(),
            "the global realm should report its actual exception"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repeated_console_evaluation_then_event_pump_stays_live() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        let mut scripts = Scripts::new().unwrap();
        let registry = ContentRegistry::new();
        let mut settings = Settings::new();
        let bundle = Bundle::default();
        let mut cursor = 0;
        let mut host = script_host::GameHost::new(
            &mut logic,
            &registry,
            &mut [],
            &mut settings,
            &bundle,
            None,
            None,
            true,
            scripts.event_hub(),
            &mut cursor,
        );
        host.mouse_world = Some((0.0, 0.0));

        let command = r#"Events.on("WaveEvent", listener);
            [Vars.world.width, Core.settings.modified, Core.bundle.locale,
             Core.input.mouseWorldX(), Vars.world.tileWorld(0, 0)].length"#;
        scripts.run_console_with_runtime(
            "var world = Vars.world; var listener = event => print(getRealClass(event).name)",
            &mut host,
        );
        for _ in 0..2 {
            assert_eq!(scripts.run_console_with_runtime(command, &mut host), "5");
            boa_engine::gc::force_collect();
        }
        assert_eq!(
            scripts.run_console_with_runtime(
                "world === Vars.world && getRealClass(world).name",
                &mut host
            ),
            "mindustry.core.World"
        );
        host.logic.events.push(LogicEvent::Wave);
        scripts.pump_events(&mut host).unwrap();
        let logs = scripts.take_logs().unwrap();
        assert_eq!(logs.len(), 2);
        assert!(logs.iter().all(|log| log.message.ends_with("WaveEvent")));
        assert_eq!(
            scripts.run_console_with_runtime(r#"Events.remove("WaveEvent", listener)"#, &mut host),
            "true"
        );
        boa_engine::gc::force_collect();
        host.logic.events.push(LogicEvent::Wave);
        scripts.pump_events(&mut host).unwrap();
        assert_eq!(scripts.take_logs().unwrap().len(), 1);
        scripts.run_console_with_runtime("Events.clear()", &mut host);
        boa_engine::gc::force_collect();
        host.logic.events.push(LogicEvent::Wave);
        scripts.pump_events(&mut host).unwrap();
        assert!(scripts.take_logs().unwrap().is_empty());
    }
}
