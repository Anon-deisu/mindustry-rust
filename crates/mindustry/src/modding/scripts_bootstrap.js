// Source: core/assets/scripts/global.js
// Source: core/src/mindustry/mod/Scripts.java
// ECMAScript host bootstrap. Classes are supplied by native Rust bindings, not
// JVM package lookups; Rhino's anonymous Java-class syntax is not ECMAScript.
"use strict";
var modName = "none";
var scriptName = "base.js";
var Call;

(function (global) {
    const classes = new Map();
    // Boa 0.20 traces object-valued ephemerons recursively during collection.
    // Keep only primitive class keys on instances, never a strong list of instances.
    const objectClasses = new WeakMap();
    const descriptors = new Map();
    const classOf = value => descriptors.get(objectClasses.get(value));
    const records = new Map();
    const cache = new Map();
    const mods = new Set();
    const logs = [];
    const nativeObjects = new WeakMap();
    const nativeCache = new Map();
    const eventCallbacks = new Map();
    const eventSubscriptions = new Set();
    // The Events proxy is weakly cached. Listener identities must survive its
    // collection and be released with their callbacks on remove or clear.
    const listenerRecords = new Map();
    let nextCallback = 1;
    let activeMod = null;
    const packages = Object.create(null);
    const own = (object, key) => Object.prototype.hasOwnProperty.call(object, key);

    function packagePath(parts) {
        let target = packages;
        for (const part of parts) {
            // importPackage exports classes, not child package names.
            if (!own(target, part)) Object.defineProperty(target, part, {value: Object.create(null)});
            target = target[part];
        }
        return target;
    }
    global.__prepareGlobalScript = function (source) {
        // The generated file lists the game's Java namespaces, including those
        // with no bound classes. Declare those namespaces before evaluating it.
        for (const [, name] of source.matchAll(/^importPackage\(Packages\.([\w.]+)\)/gm)) {
            packagePath(name.split("."));
        }
        // Share the context variables with __scriptContext. Rhino accepts
        // "new Interface(){...}"; our constructors take the body as an object.
        return source.replace(/^let (scriptName|modName) =/gm, "var $1 =")
            .replace(/^(const \w+ = method => new [\w.]+)\(\)\{(run|get): method\}/gm, "$1({$2: method})");
    };

    function installClass(name, ctor, adaptable) {
        if (classes.has(name)) throw new Error("Host class already registered: " + name);
        if (typeof ctor !== "function") throw new TypeError("Host constructor must be callable");
        const descriptor = Object.freeze({name: name, adaptable: adaptable});
        descriptors.set(name, descriptor);
        const wrapped = function (...args) {
            const result = Reflect.construct(ctor, args);
            objectClasses.set(result, name);
            return result;
        };
        wrapped.prototype = ctor.prototype;
        Object.setPrototypeOf(wrapped, ctor);
        Object.defineProperty(wrapped, "__hostClass", {value: descriptor});
        classes.set(name, wrapped);
        const segments = name.split(".");
        const target = packagePath(segments.slice(0, -1));
        target[segments[segments.length - 1]] = wrapped;
        return wrapped;
    }
    function normalize(path) {
        const segments = [];
        for (const part of path.split("/")) {
            if (part === "" || part === ".") continue;
            if (part === "..") {
                if (!segments.length) throw new Error("Module path escapes scripts root: " + path);
                segments.pop();
            } else segments.push(part);
        }
        return segments.join("/");
    }
    function resolve(id, mod, directory) {
        if (typeof id !== "string") throw new TypeError("Module ID must be a string");
        if (id.startsWith("/") || id.includes("\\")) throw new Error("Invalid module ID: " + id);
        const slash = id.indexOf("/");
        if (slash > 0 && mods.has(id.slice(0, slash))) {
            mod = id.slice(0, slash);
            id = id.slice(slash + 1);
            directory = "";
        }
        const relative = id.startsWith("./") || id.startsWith("../");
        const path = normalize((relative ? directory : "") + id) + ".js";
        return {key: mod + "/" + path, mod: mod, path: path};
    }
    function requireFrom(id, mod, directory) {
        if (mod === null) throw new Error("require() needs an active mod");
        const resolved = resolve(id, mod, directory);
        if (cache.has(resolved.key)) return cache.get(resolved.key).exports;
        if (!records.has(resolved.key)) throw new Error("Module not found: " + resolved.key);
        const record = records.get(resolved.key);
        const module = {id: resolved.key, uri: record.file, exports: {}};
        // Cache before execution: cycles observe the same partially built exports.
        cache.set(resolved.key, module);
        const slash = resolved.path.lastIndexOf("/");
        const childDirectory = slash < 0 ? "" : resolved.path.slice(0, slash + 1);
        const localRequire = id => requireFrom(id, resolved.mod, childDirectory);
        const prior = activeMod;
        activeMod = resolved.mod;
        try {
            const body = new Function("require", "exports", "module", "__filename", "__dirname",
                "'use strict';\n" + record.source + "\n//# sourceURL=" + resolved.key);
            body(localRequire, module.exports, module, record.file, childDirectory);
        } catch (error) {
            cache.delete(resolved.key);
            throw error;
        } finally {
            activeMod = prior;
        }
        return module.exports;
    }
    global.Packages = packages;
    global.__registerHostClass = installClass;
    global.__installScriptModules = function (values) {
        records.clear();
        cache.clear();
        mods.clear();
        for (const value of values) {
            mods.add(value.mod);
            records.set(value.mod + "/" + value.path, value);
        }
    };
    global.__scriptContext = function (name, file) {
        activeMod = name;
        if (name !== null) { modName = name; scriptName = file; }
    };
    global.__takeScriptLogs = function () { return logs.splice(0, logs.length); };
    global.__formatScriptValue = function (value) {
        if (Array.isArray(value) || ArrayBuffer.isView(value)) return "[" + Array.from(value, String).join(", ") + "]";
        return String(value);
    };
    packagePath(["java", "util"]).Arrays = Object.freeze({
        toString: global.__formatScriptValue,
        fill(array, ...args) {
            if (args.length === 1) array.fill(args[0]);
            else array.fill(args[2], args[0], args[1]);
        },
        equals: (a, b) => a === b || (a !== null && b !== null && a.length === b.length &&
            a.every((value, i) => Object.is(value, b[i])))
    });
    // Source: Arc/arc-core/src/arc/graphics/Texture.java
    function textureEnum(entries, methods) {
        const type = {};
        type.all = Object.entries(entries).map(([name, glEnum], ordinal) =>
            type[name] = Object.freeze({name: () => name, ordinal: () => ordinal, toString: () => name,
                glEnum, ...methods(glEnum)}));
        type.values = () => type.all.slice();
        return Object.freeze(type);
    }
    packagePath(["arc", "graphics"]).Texture = Object.freeze({
        TextureFilter: textureEnum({
            nearest: 0x2600, linear: 0x2601, mipMap: 0x2703, mipMapNearestNearest: 0x2700,
            mipMapLinearNearest: 0x2701, mipMapNearestLinear: 0x2702, mipMapLinearLinear: 0x2703
        }, value => ({isMipMap: () => value !== 0x2600 && value !== 0x2601})),
        TextureWrap: textureEnum({mirroredRepeat: 0x8370, clampToEdge: 0x812f, repeat: 0x2901},
            value => ({getGLEnum: () => value}))
    });
    // Source: core/src/mindustry/net/Packets.java:AdminAction
    // Keep the enum instances shared with AdminRequestEvent.action.
    const adminActionClass = "mindustry.net.Packets.AdminAction";
    const AdminAction = {};
    descriptors.set(adminActionClass, Object.freeze({name: adminActionClass, adaptable: false}));
    AdminAction.all = ["kick", "ban", "trace", "wave", "switchTeam"].map((name, ordinal) => {
        const action = Object.freeze({name: () => name, ordinal: () => ordinal, toString: () => name});
        objectClasses.set(action, adminActionClass);
        AdminAction[name] = action;
        return action;
    });
    AdminAction.values = () => AdminAction.all.slice();
    AdminAction.valueOf = name => {
        const value = AdminAction.all.find(action => action.name() === name);
        if (value === undefined) throw new Error("No such AdminAction: " + name);
        return value;
    };
    packagePath(["mindustry", "net"]).Packets = {AdminAction: Object.freeze(AdminAction)};
    global.require = id => requireFrom(id, activeMod, "");
    global.importPackage = function (pkg) {
        if (pkg === null || typeof pkg !== "object") throw new TypeError("Package has no native Rust binding");
        for (const key of Object.keys(pkg)) {
            if (!own(global, key)) global[key] = pkg[key];
        }
    };
    global.importClass = function (type) {
        const nativeClass = classOf(type);
        if (nativeClass !== undefined) {
            const name = nativeClass.name.split(".").pop();
            if (own(global, name) && global[name] !== type) throw new Error("Conflicting imported class: " + name);
            global[name] = type;
            return;
        }
        if (typeof type !== "function" || !own(type, "__hostClass")) throw new TypeError("Class has no native Rust binding");
        const name = type.__hostClass.name.split(".").pop();
        if (own(global, name) && global[name] !== type) throw new Error("Conflicting imported class: " + name);
        global[name] = type;
    };
    global.JavaAdapter = function (Base, definition, ...args) {
        if (typeof Base !== "function" || !own(Base, "__hostClass") || !Base.__hostClass.adaptable) {
            throw new TypeError("JavaAdapter needs an adaptable native Rust host class");
        }
        if (definition === null || typeof definition !== "object") throw new TypeError("Adapter definition must be an object");
        const instance = Reflect.construct(Base, args);
        for (const name of Object.keys(definition)) {
            if (typeof definition[name] !== "function") continue;
            if (typeof instance[name] === "function") instance["super$" + name] = instance[name].bind(instance);
            instance[name] = definition[name];
        }
        return instance;
    };
    global.extend = function (Base, ...args) {
        const definition = args.pop();
        const instance = JavaAdapter(Base, definition, ...args);
        for (const name of Object.keys(definition)) {
            if (typeof definition[name] !== "function") instance[name] = definition[name];
        }
        return instance;
    };
    global.getRealClass = value => value === null || (typeof value !== "object" && typeof value !== "function")
        ? null : classOf(value);
    global.log = (source, value) => { logs.push({level: "info", source: String(source), message: String(value)}); };
    global.print = value => global.log(modName + "/" + scriptName, value);
    global.newFloats = capacity => new Float32Array(capacity);
    const scripts = Object.freeze({log: global.log, newFloats: global.newFloats, getClass: global.getRealClass});
    global.__scriptUtilities = scripts;

    // Native Rust handles are wrapped once per semantic identity.  The Rust
    // side receives only the hidden `NativeReceiver`; all field and method
    // access goes through the host provider for the current application scope.
    const contentClasses = new Set([
        "mindustry.type.Item", "mindustry.world.Block", "mindustry.type.Liquid",
        "mindustry.type.StatusEffect", "mindustry.type.UnitType", "mindustry.type.Weather"
    ]);
    const contentMethods = new Set([
        "getContentType", "compareTo", "isVanilla", "isModded", "isPatchContent", "hasErrored",
        "getLogicId", "isBanned", "showUnlock", "isHidden", "logicVisible",
        "displayDescription", "isOnPlanet", "unlocked", "locked", "unlockedNow",
        "unlockedHost", "unlockedNowHost", "quietUnlock", "clearUnlock"
    ]);
    const hostMethodsFor = (className, key) => {
        if (contentClasses.has(className)) return contentMethods;
        if (className === "arc.Input") return new Set(["mouseWorldX", "mouseWorldY"]);
        if (className === "arc.Settings") return new Set(["get", "has", "put", "remove", "getBool", "getInt", "getFloat", "getString"]);
        if (className === "arc.util.I18NBundle") return new Set(["get", "has"]);
        if (className === "mindustry.core.World") return new Set(["tile", "tileWorld", "buildWorld"]);
        if (className === "mindustry.core.ContentLoader") return new Set(["getByName", "getByID", "getById"]);
        if (className === "mindustry.gen.Player") return new Set(["unit", "team", "core", "isLocal"]);
        if (className === "mindustry.logic.GlobalVars") return new Set([
            "put", "get", "set", "remove", "putEntry", "putEntryOnly", "getEntries",
            "lookupContent", "lookupLogicId", "waitVar"
        ]);
        if (className === "mindustry.logic.LVar") return new Set([
            "building", "obj", "team", "bool", "num", "numOrNan", "numf", "numfWorld",
            "numfOrNan", "numi", "setbool", "setnum", "setobj", "setconst", "setlink", "set"
        ]);
        if (className === "mindustry.logic.LAccess") return key === "singleton:LAccess"
            ? new Set(["values"]) : new Set(["name", "ordinal"]);
        if (className === "arc.struct.Seq") return new Set([
            "get", "first", "peek", "isEmpty", "any", "toArray"
        ]);
        if (className === "mindustry.game.Team") return new Set([
            "get", "values", "items", "core", "active", "isAlive", "isAI", "isOnlyAI",
            "needsFlowField", "activateUnitFactories", "localized", "coloredName", "compareTo"
        ]);
        if (className === "mindustry.world.modules.ItemModule" && key !== "singleton:ItemModule") return new Set([
            "copy", "length", "total", "any", "empty", "first", "take", "get", "has",
            "set", "add", "remove", "clear", "getFlowRate", "hasFlowItem", "stopFlow",
            "handleFlow", "undoFlow"
        ]);
        if (className === "mindustry.ctype.ContentType") return new Set(["name", "ordinal"]);
        if (className === "mindustry.game.EventType.Trigger") return new Set(["name", "ordinal"]);
        if (className === "arc.Events") return new Set(["on", "run", "remove", "clear", "fire"]);
        if (className === "mindustry.gen.Call") return new Set(["sendMessage"]);
        return new Set();
    };
    global.__wrapNativeReceiver = function (native, key, className) {
        if (className === adminActionClass) {
            const value = AdminAction.all[Number(key.slice("admin-action:".length))];
            nativeObjects.set(value, native);
            return value;
        }
        const previous = nativeCache.get(String(key));
        if (previous !== undefined) {
            const existing = previous.deref();
            if (existing !== undefined) return existing;
        }
        const target = {};
        nativeObjects.set(target, native);
        const nativeClass = String(className);
        const methods = hostMethodsFor(nativeClass, key);
        if (!descriptors.has(nativeClass)) {
            descriptors.set(nativeClass, Object.freeze({name: nativeClass, adaptable: false}));
        }
        objectClasses.set(target, nativeClass);
        Object.defineProperty(target, Symbol.toStringTag, {value: String(className)});
        Object.defineProperty(target, "toString", {
            configurable: true,
            value: contentClasses.has(nativeClass) || key.startsWith("team:")
                    || key.startsWith("items:") || key.startsWith("logic:access:")
                ? (...args) => global.__hostCall(native, "toString", ...args)
                : () => String(className) + "{" + String(key) + "}"
        });
        const proxy = new Proxy(target, {
            get(object, property, receiver) {
                if (Reflect.has(object, property)) return Reflect.get(object, property, receiver);
                if (typeof property === "symbol") return Reflect.get(object, property, receiver);
                if (methods.has(String(property))) {
                    return (...args) => global.__hostCall(native, String(property), ...args);
                }
                return global.__hostGet(native, String(property));
            },
            set(object, property, value, receiver) {
                if (Reflect.has(object, property)) return Reflect.set(object, property, value, receiver);
                if (typeof property === "symbol") throw new TypeError("Native fields require string names");
                global.__hostSet(native, String(property), value);
                return true;
            }
        });
        if (className === "mindustry.mod.Mods") {
            Object.defineProperties(target, {
                scripts: {value: scripts},
                getScripts: {value: () => scripts}
            });
        }
        if (className === "mindustry.logic.LVar") {
            Object.defineProperty(target, "toString", {value() {
                const value = proxy.isobj ? String(proxy.objval) : global.__hostCall(native, "__numberText");
                return proxy.name + ": " + value + (proxy.constant ? " [const]" : "");
            }});
        }
        if (className === "arc.struct.Seq") {
            Object.defineProperties(target, {
                [Symbol.iterator]: {value: function* () {
                    for (let i = 0; i < proxy.size; i++) yield proxy.get(i);
                }},
                each: {value(consumer) {
                    const length = proxy.size;
                    for (let i = 0; i < length; i++) {
                        if (typeof consumer === "function") consumer(proxy.get(i));
                        else consumer.get(proxy.get(i));
                    }
                }},
                find: {value(predicate) {
                    for (const value of proxy) {
                        if (typeof predicate === "function" ? predicate(value) : predicate.get(value)) return value;
                    }
                    return null;
                }}
            });
        }
        if (className === "mindustry.entities.Units") {
            // Units.closestEnemy: invoke Boolf on each non-dead candidate in
            // TeamData tree order, before testing targetability, fog and range.
            Object.defineProperty(target, "closestEnemy", {
                value(team, x, y, range, predicate) {
                    let result = null, distance = 0, priority = -99999;
                    for (const unit of global.__hostCall(native, "__enemyCandidates", team, x, y, range)) {
                        if (unit.dead) continue;
                        if (!(typeof predicate === "function" ? predicate(unit) : predicate.get(unit))) continue;
                        const rank = global.__hostCall(native, "__enemyRank", team, x, y, range, unit);
                        if (rank === null) continue;
                        const [dst2, targetPriority] = rank;
                        if ((result === null || dst2 < distance || targetPriority > priority)
                                && targetPriority >= priority) {
                            result = unit;
                            distance = dst2;
                            priority = targetPriority;
                        }
                    }
                    return result;
                }
            });
        }
        if (key.startsWith("items:")) {
            Object.defineProperties(target, {
                each: {value(consumer) {
                    for (let i = 0; i < proxy.length(); i++) {
                        const amount = proxy.get(i);
                        if (amount !== 0) {
                            const item = global.Vars.content.getByID(global.ContentType.item, i);
                            if (typeof consumer === "function") consumer(item, amount);
                            else consumer.accept(item, amount);
                        }
                    }
                }},
                sum: {value(calculator) {
                    let sum = 0;
                    for (let i = 0; i < proxy.length(); i++) {
                        const amount = proxy.get(i);
                        if (amount > 0) {
                            const item = global.Vars.content.getByID(global.ContentType.item, i);
                            const value = typeof calculator === "function"
                                ? calculator(item, amount) : calculator.get(item, amount);
                            sum = Math.fround(sum + Math.fround(value));
                        }
                    }
                    return sum;
                }}
            });
        }
        if (className === "arc.Events") {
            Object.defineProperties(target, {
                on: {value: (type, listener) => subscribe(type, listener, false)},
                run: {value: (type, listener) => subscribe(type, listener, true)},
                remove: {value: (type, listener) => remove(type, listener)},
                clear: {value: () => {
                    global.__hostCall(native, "__clear");
                    for (const id of eventSubscriptions) global.__releaseHostCallback(id);
                    eventSubscriptions.clear();
                    listenerRecords.clear();
                    return undefined;
                }}
            });
            const callbackFor = listener => {
                if (typeof listener === "function") return listener;
                if (listener !== null && typeof listener === "object") {
                    if (typeof listener.get === "function") return value => listener.get(value);
                    if (typeof listener.run === "function") return value => listener.run(value);
                }
                throw new TypeError("Events listener must be a function or callback object");
            };
            const eventName = type => {
                if (type !== null && typeof type === "object" && type[Symbol.toStringTag] === "mindustry.game.EventType.Trigger") {
                    return "trigger:" + type.name();
                }
                return eventTypeName(type);
            };
            const subscribe = (type, listener, trigger) => {
                const name = eventName(type);
                const callback = global.__registerHostCallback(callbackFor(listener), "call");
                const key = (trigger || name.startsWith("trigger:")) && !name.startsWith("trigger:")
                    ? "trigger:" + name : name;
                const id = global.__hostSubscribe(native, key, callback);
                eventSubscriptions.add(id);
                let records = listenerRecords.get(listener);
                if (records === undefined) { records = []; listenerRecords.set(listener, records); }
                records.push({name: name, id: id});
                return listener;
            };
            const remove = (type, listener) => {
                const name = eventName(type);
                const records = listenerRecords.get(listener);
                if (records === undefined) return false;
                const index = records.findIndex(record => record.name === name);
                if (index < 0) return false;
                const record = records[index];
                const removed = global.__hostCall(native, "__remove", record.name, record.id);
                if (removed) {
                    records.splice(index, 1);
                    if (records.length === 0) listenerRecords.delete(listener);
                    eventSubscriptions.delete(record.id);
                    global.__releaseHostCallback(record.id);
                }
                return removed;
            };
        }
        if (className === "mindustry.core.ContentLoader") {
            Object.defineProperties(target, {
                getByName: {value: (type, name) => global.__hostCall(native, "getByName", type, name)},
                getByID: {value: (type, id) => global.__hostCall(native, "getByID", type, id)},
                getById: {value: (type, id) => global.__hostCall(native, "getByID", type, id)}
            });
        }
        if (contentClasses.has(nativeClass)) {
            Object.defineProperty(target, "contentType", {
                get: () => global.__hostGet(native, "contentType")
            });
        }
        nativeObjects.set(proxy, native);
        objectClasses.set(proxy, nativeClass);
        nativeCache.set(String(key), new WeakRef(proxy));
        return proxy;
    };
    global.__unwrapNativeReceiver = function (value) {
        const native = nativeObjects.get(value);
        if (native === undefined) throw new TypeError("Expected a canonical native object");
        return native;
    };
    global.__registerHostCallback = function (value, method) {
        if (typeof value !== "function" && (value === null || typeof value[method] !== "function")) {
            throw new TypeError("Host callback must be callable");
        }
        const id = nextCallback++;
        eventCallbacks.set(id, {value: value, method: String(method)});
        return id;
    };
    global.__releaseHostCallback = function (id) { return eventCallbacks.delete(Number(id)); };
    global.__dispatchHostEvent = function (id, payload) {
        const record = eventCallbacks.get(Number(id));
        if (record === undefined) throw new Error("Unregistered native event callback: " + id);
        if (typeof record.value === "function") return record.value(payload);
        return record.value[record.method](payload);
    };
    const eventTypeName = value => {
        if (value === null || value === undefined) throw new TypeError("Event type is required");
        if (typeof value === "string") return value;
        const descriptor = classOf(value);
        if (descriptor) return descriptor.name.split(".").pop();
        if (own(value, "__hostClass")) return value.__hostClass.name.split(".").pop();
        const tag = value[Symbol.toStringTag];
        if (tag) return String(tag).split(".").pop();
        return String(value);
    };
    global.__hostEventsOn = function (native, type, listener) {
        const callback = global.__registerHostCallback(listener, "call");
        const name = eventTypeName(type);
        try { global.__hostSubscribe(native, name, callback); }
        catch (error) { global.__releaseHostCallback(callback); throw error; }
        return callback;
    };
    global.__hostEventsRun = function (native, trigger, listener) {
        const callback = global.__registerHostCallback(listener, "call");
        const name = eventTypeName(trigger);
        try { global.__hostSubscribe(native, "trigger:" + name, callback); }
        catch (error) { global.__releaseHostCallback(callback); throw error; }
        return callback;
    };
    global.__hostEventsRemove = function (native, type, listener) {
        const name = eventTypeName(type);
        const callback = listener && listener.__hostCallback;
        if (callback === undefined) return false;
        const removed = global.__hostCall(native, "__remove", name, callback);
        if (removed) global.__releaseHostCallback(callback);
        return removed;
    };

    for (const [name, className] of [
        ["Vars", "mindustry.Vars"], ["Core", "arc.Core"], ["Units", "mindustry.entities.Units"],
        ["Team", "mindustry.game.Team"], ["Groups", "mindustry.gen.Groups"],
        ["LAccess", "mindustry.logic.LAccess"], ["GlobalVars", "mindustry.logic.GlobalVars"],
        ["ContentType", "mindustry.ctype.ContentType"], ["Items", "mindustry.content.Items"],
        ["Blocks", "mindustry.content.Blocks"], ["Liquids", "mindustry.content.Liquids"],
        ["StatusEffects", "mindustry.content.StatusEffects"], ["Events", "arc.Events"],
        ["EventType", "mindustry.game.EventType"]
    ]) {
        const getter = () => global.__hostRoot(name);
        Object.defineProperty(global, name, {enumerable: true, configurable: true, get: getter});
        const segments = className.split(".");
        const target = packagePath(segments.slice(0, -1));
        Object.defineProperty(target, segments[segments.length - 1], {
            enumerable: true, configurable: true, get: getter
        });
    }
    Object.defineProperty(packages.mindustry.gen, "Call", {
        enumerable: true, get: () => global.__hostRoot("Call")
    });
    global.ItemModule = installClass("mindustry.world.modules.ItemModule", function () {
        return global.__hostCall(global.__hostRoot("ItemModule"), "new");
    }, false);
    Object.defineProperty(global.ItemModule, "empty", {
        get: () => global.__hostRoot("ItemModule").empty
    });
    global.LVar = installClass("mindustry.logic.LVar", function (...args) {
        return global.__hostCall(global.GlobalVars, "__newLVar", ...args);
    }, false);
    global.LVar.invalid = value => global.__hostCall(global.GlobalVars, "__invalid", value);
    // EventType is a live host receiver, not a package. Resolve its nested
    // enum only inside a runtime scope, just like the other host roots.
    Object.defineProperty(global, "Trigger", {
        enumerable: true, configurable: true, get: () => global.EventType.Trigger
    });

    // Arc single-method interfaces carry actual JS callbacks. Rust consumers use
    // JavaAdapter::call, so callback errors propagate through the host call.
    for (const [name, method, helper] of [
        ["java.lang.Runnable", "run", "run"],
        ["arc.func.Boolf", "get", "boolf"], ["arc.func.Boolp", "get", "boolp"],
        ["arc.func.Floatf", "get", "floatf"], ["arc.func.Floatp", "get", "floatp"],
        ["arc.func.Cons", "get", "cons"], ["arc.func.Prov", "get", "prov"], ["arc.func.Func", "get", "func"]
    ]) {
        const ctor = installClass(name, function (definition) {
            if (arguments.length === 0) return;
            const callback = typeof definition === "function" ? definition : definition[method];
            if (typeof callback !== "function") throw new TypeError(name + "." + method + " requires a callback");
            this[method] = callback;
        }, true);
        global[name.split(".").pop()] = ctor;
        global[helper] = callback => {
            if (typeof callback !== "function") throw new TypeError(name + " requires a callback");
            return JavaAdapter(ctor, {[method]: callback});
        };
    }
    global.java = packages.java;
})(globalThis);
