// Source: core/assets/scripts/global.js
// Source: core/src/mindustry/mod/Scripts.java
// ECMAScript host bootstrap. Classes are supplied by native Rust bindings, not
// JVM package lookups; Rhino's anonymous Java-class syntax is not ECMAScript.
"use strict";
var modName = "none";
var scriptName = "base.js";

(function (global) {
    const classes = new Map();
    const objectClasses = new WeakMap();
    const records = new Map();
    const cache = new Map();
    const mods = new Set();
    const logs = [];
    let activeMod = null;
    const packages = Object.create(null);
    const own = (object, key) => Object.prototype.hasOwnProperty.call(object, key);

    function installClass(name, ctor, adaptable) {
        if (classes.has(name)) throw new Error("Host class already registered: " + name);
        if (typeof ctor !== "function") throw new TypeError("Host constructor must be callable");
        const descriptor = Object.freeze({name: name, adaptable: adaptable});
        const wrapped = function (...args) {
            const result = Reflect.construct(ctor, args);
            objectClasses.set(result, descriptor);
            return result;
        };
        wrapped.prototype = ctor.prototype;
        Object.setPrototypeOf(wrapped, ctor);
        Object.defineProperty(wrapped, "__hostClass", {value: descriptor});
        classes.set(name, wrapped);
        const segments = name.split(".");
        let target = packages;
        for (let i = 0; i < segments.length - 1; i++) {
            if (!own(target, segments[i])) target[segments[i]] = Object.create(null);
            target = target[segments[i]];
        }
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
    global.require = id => requireFrom(id, activeMod, "");
    global.importPackage = function (pkg) {
        if (pkg === null || typeof pkg !== "object") throw new TypeError("Package has no native Rust binding");
        for (const key of Object.keys(pkg)) {
            if (!own(global, key)) global[key] = pkg[key];
        }
    };
    global.importClass = function (type) {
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
        ? null : objectClasses.get(value);
    global.log = (source, value) => { logs.push({level: "info", source: String(source), message: String(value)}); };
    global.print = value => global.log(modName + "/" + scriptName, value);
    global.newFloats = capacity => new Float32Array(capacity);
    const scripts = Object.freeze({log: global.log, newFloats: global.newFloats, getClass: global.getRealClass});
    global.__scriptUtilities = scripts;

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
