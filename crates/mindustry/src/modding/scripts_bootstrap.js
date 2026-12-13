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
    // Values are weak: the cache must not retain removed world objects. The
    // native receiver is owned by its reachable proxy and traces no JS data.
    const nativeObjects = new WeakMap();
    const nativeCache = new Map();
    const nativeClasses = new Map();
    const eventCallbacks = new Map();
    const eventSubscriptions = new Map();
    // Units.closestEnemy uses these static scratch fields in the Java source;
    // nested predicate queries share them rather than receiving private copies.
    const closest = {result: null, distance: 0, priority: -99999};
    let nextCallback = 1;
    let activeMod = null;
    const packages = Object.create(null);
    const own = (object, key) => Object.prototype.hasOwnProperty.call(object, key);
    // Rhino exposes java.lang.Class for getClass()/getRealClass(). Keep the
    // native descriptor identity, but provide the scalar Class methods that
    // scripts commonly use when inspecting host receivers.
    function classDescriptor(name, adaptable) {
        const separator = name.lastIndexOf(".");
        const simple = separator < 0 ? name : name.slice(separator + 1);
        const descriptor = {
            name, adaptable,
            getName: () => name,
            getSimpleName: () => simple,
            getCanonicalName: () => name,
            toString: () => "class " + name,
            isAssignableFrom: other => {
                if (other === null || (typeof other !== "object" && typeof other !== "function")) return false;
                const candidate = own(other, "__hostClass") ? other.__hostClass : other;
                return typeof candidate.name === "string" && candidate.name === name;
            }
        };
        return Object.freeze(descriptor);
    }
    global.__sweepNativeReceivers = function () {
        for (const [key, weak] of nativeCache) if (weak.deref() === undefined) nativeCache.delete(key);
    };

    function callback(value, method, ...args) {
        if (typeof value === "function") return value(...args);
        if (value !== null && typeof value[method] === "function") return value[method](...args);
        throw new TypeError("Expected callback or " + method + " interface");
    }
    function nativeClassName(value) {
        const descriptor = objectClasses.get(value);
        return descriptor === undefined ? undefined : descriptor.name;
    }
    // Adapts one retained Java cursor to ECMAScript's iterator result protocol.
    // Each next() reads its original live backing table through the native cursor.
    function nativeIteration(iterator) {
        return {
            next() {
                return iterator.hasNext() ? {value: iterator.next(), done: false} : {value: undefined, done: true};
            },
            [Symbol.iterator]() { return this; }
        };
    }
    function collectionArray(value) {
        if (Array.isArray(value)) return {
            length: value.length,
            sequence: false,
            at(index) {
                if (index < 0 || index >= value.length) throw new RangeError("Array index: " + index);
                return value[index];
            }
        };
        const name = nativeClassName(value);
        if (name === "arc.struct.Seq") return {
            length: value.size,
            sequence: true,
            at: index => value.get(index)
        };
        if (name !== undefined && name.endsWith("[]")) return {
            length: value.length,
            sequence: false,
            at: index => value.get(index)
        };
        return null;
    }
    function closestEnemy(receiver, team, x, y, range, predicate) {
        x = Math.fround(x); y = Math.fround(y); range = Math.fround(range);
        if (team === global.Team.derelict) return null;
        closest.result = null; closest.distance = 0; closest.priority = -99999;
        const limit = Math.fround(range * range);
        for (const unit of receiver.__closestCandidates(team, x, y, range)) {
            // The predicate runs with no native runtime borrow. All following
            // reads resolve the same canonical unit again, including mutations
            // made by the predicate and nested closestEnemy calls.
            if (unit.dead || !callback(predicate, "get", unit) || unit.team === global.Team.derelict ||
                !receiver.__targetable(unit, team) || receiver.__inFogTo(unit, team)) continue;
            const size = unit.hitSize;
            const dst2 = Math.fround(unit.dst2(x, y) - Math.fround(size * size));
            const targetPriority = unit.type.targetPriority;
            if (dst2 < limit && (closest.result === null || dst2 < closest.distance || targetPriority > closest.priority) && targetPriority >= closest.priority) {
                closest.result = unit; closest.distance = dst2; closest.priority = targetPriority;
            }
        }
        return closest.result;
    }
    global.__wrapNativeReceiver = function (native, key, className, fields, methods) {
        const previous = nativeCache.get(key);
        if (previous !== undefined) {
            const existing = previous.deref();
            if (existing !== undefined) return existing;
        }
        if (!nativeClasses.has(className)) nativeClasses.set(className, classDescriptor(className, false));
        const descriptor = nativeClasses.get(className);
        const constructible = methods.includes("<init>");
        const target = constructible ? function (...args) {
            return global.__hostCall(native, "<init>", ...args);
        } : native;
        if (className === "mindustry.Vars") {
            Object.defineProperty(target, "mods", {value: scriptMods, enumerable: true});
        }
        if (className === "mindustry.core.ContentLoader") {
            Object.defineProperties(target, {
                transformName: {value: name => activeMod === null ? name : modName + "-" + name},
                each: {value: cons => {
                    for (const seq of proxy.getContentMap()) seq.each(cons);
                }}
            });
        }
        Object.defineProperty(target, "__hostClass", {value: descriptor});
        Object.defineProperty(target, Symbol.toStringTag, {value: className});
        Object.defineProperty(target, "toString", {value: () => global.__hostCall(native, "toString"), configurable: true});
        Object.defineProperty(target, "getClass", {value: () => descriptor, configurable: true});
        for (const field of fields) Object.defineProperty(target, field, {
            enumerable: true, configurable: true,
            get: () => global.__hostGet(native, field),
            set: value => global.__hostSet(native, field, value)
        });
        for (const method of methods) if (method !== "<init>") Object.defineProperty(target, method, {
            configurable: true, writable: true,
            value: (...args) => global.__hostCall(native, method, ...args)
        });
        let proxy;
        if (className === "mindustry.entities.Units") {
            Object.defineProperty(target, "closestEnemy", {value: (...args) => closestEnemy(proxy, ...args)});
        }
        if (className === "mindustry.entities.EntityGroup" || className === "arc.struct.Seq") {
            const group = className === "mindustry.entities.EntityGroup";
            const size = () => group ? proxy.size() : proxy.size;
            const at = index => group ? proxy.index(index) : proxy.get(index);
            Object.defineProperties(target, {
                each: {value: (predicate, consumer) => {
                    if (group) {
                        proxy.__eachBegin();
                        for (let entity = proxy.__eachNext(); entity !== null; entity = proxy.__eachNext()) {
                            if (consumer === undefined) callback(predicate, "get", entity);
                            else if (callback(predicate, "get", entity)) callback(consumer, "get", proxy.__eachCurrent());
                        }
                    } else {
                        for (let index = 0; index < size(); index++) {
                            if (consumer === undefined) callback(predicate, "get", at(index));
                            else if (callback(predicate, "get", at(index))) callback(consumer, "get", at(index));
                        }
                    }
                }},
                find: {value: predicate => {
                    for (let index = 0; index < size(); index++) if (callback(predicate, "get", at(index))) return at(index);
                    return null;
                }},
                contains: {value: (value, ...args) => {
                    if (className === "arc.struct.Seq" && (value === null || nativeObjects.has(value) || typeof value !== "object" && typeof value !== "function")) {
                        return global.__hostCall(native, "contains", value, ...args);
                    }
                    return proxy.find(value) !== null;
                }},
                [Symbol.iterator]: {value: function* () { for (let index = 0; index < size(); index++) yield at(index); }}
            });
        }
        if (key.startsWith("rulescollection:") && className === "arc.struct.ObjectSet" && !constructible) {
            Object.defineProperties(target, {
                each: {value: consumer => {
                    const iterator = proxy.iterator();
                    while (iterator.hasNext()) callback(consumer, "get", iterator.next());
                }},
                find: {value: predicate => {
                    const iterator = proxy.iterator();
                    while (iterator.hasNext()) {
                        const value = iterator.next();
                        if (callback(predicate, "get", value)) return value;
                    }
                    return null;
                }},
                select: {value: predicate => {
                    const result = global.__hostCall(native, "__emptyCopy");
                    const iterator = proxy.iterator();
                    while (iterator.hasNext()) {
                        const value = iterator.next();
                        if (callback(predicate, "get", value)) result.add(value);
                    }
                    return result;
                }},
                addAll: {value: (...args) => {
                    if (args.length === 1 && nativeClassName(args[0]) === "arc.struct.ObjectSet") {
                        return global.__hostCall(native, "addAll", args[0]);
                    }
                    let source = args.length === 1 || args.length === 3 ? collectionArray(args[0]) : null;
                    const range = source !== null && args.length === 3;
                    if (source === null) source = collectionArray(args);
                    const offset = range ? Math.trunc(Number(args[1])) : 0;
                    const length = range ? Math.trunc(Number(args[2])) : source.length;
                    if (source.sequence && offset + length > source.length) {
                        throw new RangeError("offset + length must be <= size: " + offset + " + " + length + " <= " + source.length);
                    }
                    proxy.ensureCapacity(length);
                    const oldSize = proxy.size;
                    for (let index = offset, end = offset + length; index < end; index++) {
                        const value = source.at(index);
                        if (value !== null) proxy.add(value);
                    }
                    return source.sequence ? undefined : oldSize !== proxy.size;
                }},
                removeAll: {value: (...args) => {
                    const source = collectionArray(args[0]);
                    if (source === null || (args.length !== 1 && (args.length !== 3 || source.sequence))) {
                        throw new TypeError("Expected ObjectSet.removeAll(array[, offset, length]) or removeAll(Seq)");
                    }
                    const offset = args.length === 3 ? Math.trunc(Number(args[1])) : 0;
                    const length = args.length === 3 ? Math.trunc(Number(args[2])) : source.length;
                    for (let index = offset, end = offset + length; index < end; index++) proxy.remove(source.at(index));
                }},
                [Symbol.iterator]: {value: () => nativeIteration(proxy.iterator())}
            });
        }
        if ((key.startsWith("rulescollection:") || key.startsWith("sectormap:")) && (className === "arc.struct.ObjectMap" || className === "arc.struct.StringMap") && !constructible) {
            Object.defineProperties(target, {
                each: {value: consumer => {
                    const iterator = proxy.entries();
                    while (iterator.hasNext()) {
                        const entry = iterator.next();
                        callback(consumer, "get", entry.key, entry.value);
                    }
                }},
                get: {value: (key, ...args) => {
                    if (args.length !== 1 || (typeof args[0] !== "function" &&
                        (args[0] === null || typeof args[0] !== "object" || typeof args[0].get !== "function"))) {
                        return global.__hostCall(native, "get", key, ...args);
                    }
                    let value = global.__hostCall(native, "get", key);
                    if (value === null) {
                        value = callback(args[0], "get");
                        global.__hostCall(native, "put", key, value);
                    }
                    return value;
                }},
                getThrow: {value: (key, provider) => {
                    if (!global.__hostCall(native, "containsKey", key)) throw callback(provider, "get");
                    return global.__hostCall(native, "get", key);
                }},
                putAll: {value: (...args) => {
                    const sourceClass = args.length === 1 ? nativeClassName(args[0]) : undefined;
                    if (sourceClass === "arc.struct.ObjectMap" || sourceClass === "arc.struct.StringMap") {
                        return global.__hostCall(native, "putAll", args[0]);
                    }
                    const values = args.length === 1 ? collectionArray(args[0]) : null;
                    const source = values === null || values.sequence ? collectionArray(args) : values;
                    // ObjectMap.putAll(Object...) deliberately ignores an unmatched final value.
                    for (let index = 0, pairs = Math.floor(source.length / 2); index < pairs; index++) {
                        global.__hostCall(native, "put", source.at(index * 2), source.at(index * 2 + 1));
                    }
                }},
                [Symbol.iterator]: {value: () => nativeIteration(proxy.entries())}
            });
        }
        if (key.startsWith("rulescollection:") && className === "arc.struct.ObjectIntMap" && !constructible) {
            Object.defineProperty(target, Symbol.iterator, {value: () => nativeIteration(proxy.entries())});
        }
        if (className === "arc.struct.ObjectSet$ObjectSetIterator" ||
            /^arc\.struct\.Object(?:Int)?Map\$(?:Entries|Keys|Values)$/.test(className)) {
            Object.defineProperty(target, Symbol.iterator, {value: () => nativeIteration(proxy.iterator())});
        }
        if (className === "mindustry.type.ItemSeq" && !constructible) {
            Object.defineProperties(target, {
                each: {value: consumer => {
                    const length = proxy.__slotCount();
                    for (let index = 0; index < length; index++) {
                        const amount = proxy.__slotAmount(index);
                        if (amount !== 0) callback(consumer, "accept", proxy.__slotItem(index), amount);
                    }
                }},
                // ItemSeq.iterator() first creates a new sequence of new stacks.
                [Symbol.iterator]: {value: function* () {
                    const iterator = proxy.iterator();
                    while (iterator.hasNext()) yield iterator.next();
                }}
            });
        }
        if (className === "arc.struct.Seq$SeqIterable$SeqIterator" ||
            className === "arc.util.serialization.JsonValue.JsonIterator") {
            Object.defineProperties(target, {
                forEachRemaining: {value: consumer => {
                    if (typeof consumer !== "function" &&
                        (consumer == null || typeof consumer.accept !== "function")) {
                        throw new TypeError("Expected callback or accept interface");
                    }
                    // Java Iterator's default method releases the native call before
                    // invoking the callback, which may advance/remove on this iterator.
                    while (proxy.hasNext()) callback(consumer, "accept", proxy.next());
                }},
                [Symbol.iterator]: {value: function* () {
                    while (proxy.hasNext()) yield proxy.next();
                }}
            });
        }
        if (className === "arc.util.serialization.JsonValue" && !constructible) {
            Object.defineProperty(target, Symbol.iterator, {value: function* () {
                const iterator = proxy.iterator();
                while (iterator.hasNext()) yield iterator.next();
            }});
        }
        if (className === "mindustry.type.Sector") {
            Object.defineProperty(target, "near", {value: (...args) => {
                if (args.length === 0) return global.__hostCall(native, "near");
                if (args.length !== 1) throw new TypeError("No Sector.near overload for " + args.length + " arguments");
                const consumer = args[0];
                // The callback overload walks tile neighbours directly; nested
                // calls to near() must not replace this traversal with tmpSeq1.
                for (let index = 0, length = proxy.__nearSize(); index < length; index++) {
                    callback(consumer, "get", proxy.__nearGet(index));
                }
            }});
        }
        const nativeArray = className.endsWith("[]");
        if (nativeArray) Object.defineProperty(target, Symbol.iterator, {value: function* () {
            for (let index = 0; index < proxy.length; index++) yield global.__hostCall(native, "get", index);
        }});
        if (className === "arc.files.Fi" && !constructible) {
            const invoke = (method, listener, member, spread = false) => {
                const id = global.__registerHostCallback(listener, member);
                if (spread) eventCallbacks.get(id).spread = true;
                try { return global.__hostCall(native, method, id); }
                finally { global.__releaseHostCallback(id); }
            };
            Object.defineProperties(target, {
                walk: {value: visitor => invoke("__walk", visitor, "get")},
                findAll: {value: (...args) => {
                    if (args.length === 0) return global.__hostCall(native, "findAll");
                    if (args.length !== 1) throw new TypeError("Fi.findAll expects no arguments or one predicate");
                    return invoke("__findAll", args[0], "get");
                }},
                list: {value: (...args) => {
                    if (args.length === 0 || args.length === 1 && typeof args[0] === "string") {
                        return global.__hostCall(native, "list", ...args);
                    }
                    if (args.length !== 1) throw new TypeError("Fi.list expects one suffix or filter");
                    const filter = args[0];
                    const type = nativeClassName(filter);
                    const method = typeof filter === "function" ? filter : filter == null ? null : filter.accept;
                    const byName = type === "java.io.FilenameFilter" ||
                        type !== "java.io.FileFilter" && typeof method === "function" && method.length >= 2;
                    return invoke(byName ? "__listFilenameFilter" : "__listFileFilter", filter, "accept", byName);
                }}
            });
        }
        if (className === "mindustry.ui.Menus") {
            const register = (method, listener) => {
                const id = global.__registerHostCallback(listener, "get");
                // Menus listeners receive the original Player and their result.
                eventCallbacks.get(id).spread = true;
                try { return global.__hostCall(native, method, id); }
                catch (error) { eventCallbacks.delete(id); throw error; }
            };
            Object.defineProperties(target, {
                registerMenu: {value: listener => register("__registerMenu", listener)},
                registerMenuBuilder: {value: listener => register("__registerMenuBuilder", listener)},
                registerTextInput: {value: listener => register("__registerTextInput", listener)}
            });
        }
        if (className === "arc.Application") {
            Object.defineProperty(target, "post", {value: runnable => {
                const id = global.__registerHostCallback(runnable, "run");
                try { global.__hostCall(native, "__post", id); }
                catch (error) { eventCallbacks.delete(id); throw error; }
            }});
        }
        if (className === "arc.Events") {
            const subscribe = (nativeMethod, type, listener, method) => {
                const id = global.__registerHostCallback(listener, method);
                try { global.__hostCall(native, nativeMethod, type, id); }
                catch (error) { eventCallbacks.delete(id); throw error; }
                if (!eventSubscriptions.has(type)) eventSubscriptions.set(type, []);
                eventSubscriptions.get(type).push({listener: listener, id: id});
            };
            Object.defineProperties(target, {
                run: {value: (type, listener) => subscribe("__run", type, listener, "run")},
                on: {value: (type, listener) => subscribe("__on", type, listener, "get")},
                remove: {value: (type, listener) => {
                    const subscriptions = eventSubscriptions.get(type);
                    if (subscriptions === undefined) return false;
                    const index = subscriptions.findIndex(record => record.listener === listener);
                    if (index < 0) return false;
                    const record = subscriptions[index];
                    const removed = global.__hostCall(native, "__remove", type, record.id);
                    if (removed) {
                        subscriptions.splice(index, 1);
                        if (!subscriptions.length) eventSubscriptions.delete(type);
                    }
                    return removed;
                }},
                clear: {value: () => {
                    global.__hostCall(native, "__clear");
                    // Native listener leases retain callbacks for a fire that
                    // already captured the old backing array before clear.
                    eventSubscriptions.clear();
                }},
                fire: {value: (...args) => global.__hostCall(native, "__fire", ...args)}
            });
        }
        proxy = new Proxy(target, {
            get(object, property, receiver) {
                if (Reflect.has(object, property)) return Reflect.get(object, property, receiver);
                if (typeof property === "symbol") return Reflect.get(object, property, receiver);
                if (nativeArray && /^(0|[1-9][0-9]*)$/.test(property)) return global.__hostCall(native, "get", Number(property));
                return global.__hostGet(native, property);
            },
            set(object, property, value, receiver) {
                if (Reflect.has(object, property)) return Reflect.set(object, property, value, receiver);
                if (typeof property === "symbol") throw new TypeError("Native fields require string names");
                if (nativeArray && /^(0|[1-9][0-9]*)$/.test(property)) {
                    global.__hostCall(native, "set", Number(property), value);
                    return true;
                }
                global.__hostSet(native, property, value);
                return true;
            }
        });
        nativeObjects.set(proxy, native);
        objectClasses.set(proxy, descriptor);
        const weak = new WeakRef(proxy);
        nativeCache.set(key, weak);
        return proxy;
    };
    global.__unwrapNativeReceiver = function (value) {
        if (!nativeObjects.has(value)) throw new TypeError("Expected a canonical native object");
        return nativeObjects.get(value);
    };
    global.__registerHostCallback = function (value, method) {
        if (typeof value !== "function" && (value === null || typeof value[method] !== "function")) {
            throw new TypeError("Host callback must be callable");
        }
        const id = nextCallback++;
        eventCallbacks.set(id, {value: value, method: method});
        return id;
    };
    global.__releaseHostCallback = function (id) {
        for (const [type, subscriptions] of eventSubscriptions) {
            const index = subscriptions.findIndex(record => record.id === id);
            if (index >= 0) subscriptions.splice(index, 1);
            if (!subscriptions.length) eventSubscriptions.delete(type);
        }
        return eventCallbacks.delete(id);
    };
    global.__dispatchHostEvent = function (id, payload) {
        if (!eventCallbacks.has(id)) throw new Error("Unregistered native event callback: " + id);
        const record = eventCallbacks.get(id);
        if (record.method === "run") return callback(record.value, record.method);
        return record.spread
            ? callback(record.value, record.method, payload[0], payload[1])
            : callback(record.value, record.method, payload);
    };

    function installClass(name, ctor, adaptable) {
        if (classes.has(name)) throw new Error("Host class already registered: " + name);
        if (typeof ctor !== "function") throw new TypeError("Host constructor must be callable");
        const descriptor = classDescriptor(name, adaptable);
        const wrapped = function (...args) {
            const result = Reflect.construct(ctor, args);
            objectClasses.set(result, descriptor);
            return result;
        };
        wrapped.prototype = ctor.prototype;
        Object.setPrototypeOf(wrapped, ctor);
        if (!own(ctor.prototype, "getClass")) Object.defineProperty(ctor.prototype, "getClass", {
            value: () => descriptor, configurable: true
        });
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
        if (record.readError != null) throw new Error(record.file + ": " + record.readError);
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
    for (const [name, className] of [
        ["Vars", "mindustry.Vars"], ["Core", "arc.Core"], ["Units", "mindustry.entities.Units"],
        ["Menus", "mindustry.ui.Menus"],
        ["Call", "mindustry.gen.Call"],
        ["Sounds", "mindustry.gen.Sounds"],
        ["Team", "mindustry.game.Team"], ["Groups", "mindustry.gen.Groups"],
        ["ContentType", "mindustry.ctype.ContentType"], ["TechTree", "mindustry.content.TechTree"],
        ["Items", "mindustry.content.Items"], ["Blocks", "mindustry.content.Blocks"],
        ["UnitTypes", "mindustry.content.UnitTypes"], ["Liquids", "mindustry.content.Liquids"],
        ["StatusEffects", "mindustry.content.StatusEffects"], ["Events", "arc.Events"],
        ["Trigger", "mindustry.game.EventType.Trigger"], ["EventType", "mindustry.game.EventType"],
        ["Json", "arc.util.serialization.Json"],
        ["JsonWriter", "arc.util.serialization.JsonWriter"],
        ["StringWriter", "java.io.StringWriter"],
        ["JsonValue", "arc.util.serialization.JsonValue"],
        ["JsonReader", "arc.util.serialization.JsonReader"],
        ["ItemSeq", "mindustry.type.ItemSeq"],
        ["VarEntry", "mindustry.logic.GlobalVars.VarEntry"],
        ["GlobalVars", "mindustry.logic.GlobalVars"],
        ["LVar", "mindustry.logic.LVar"],
        // Register nested class before its owner, as EventType.Trigger above.
        ["ExportStat", "mindustry.game.SectorInfo.ExportStat"],
        ["SectorInfo", "mindustry.game.SectorInfo"],
        ["Schematic", "mindustry.game.Schematic"],
        ["Fi", "arc.files.Fi"],
        ["FileType", "arc.Files.FileType"],
        ["ItemStack", "mindustry.type.ItemStack"],
        ["AdminAction", "mindustry.net.Packets.AdminAction"],
        ["MenuResult", "mindustry.ui.builder.MenuResult"],
        ["Gamemode", "mindustry.game.Gamemode"],
        ["DataAssetType", "mindustry.mod.data.DataAssetType"]
    ]) {
        const segments = className.split(".");
        let target = packages;
        for (let i = 0; i < segments.length - 1; i++) {
            if (!own(target, segments[i])) target[segments[i]] = Object.create(null);
            target = target[segments[i]];
        }
        const getter = () => global.__hostRoot(name);
        Object.defineProperty(target, segments[segments.length - 1], {enumerable: true, get: getter});
        Object.defineProperty(global, name, {enumerable: true, get: getter});
    }
    // Install short names from the native event registry, without resolving a
    // receiver until the application enters the script's runtime scope.
    global.__importEventTypes = names => {
        for (const name of names) Object.defineProperty(global, name, {
            enumerable: true, get: () => global.EventType[name]
        });
    };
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
        const descriptor = (typeof value === "object" && value !== null) ? objectClasses.get(value) : undefined;
        if (descriptor !== undefined && descriptor.name.endsWith("[]")) {
            return "[" + Array.from(value, String).join(", ") + "]";
        }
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
        if (type === null || (typeof type !== "function" && typeof type !== "object") || !own(type, "__hostClass")) throw new TypeError("Class has no native Rust binding");
        const name = type.__hostClass.name.split(".").pop();
        if (own(global, name)) {
            if (global[name] !== type) throw new Error("Conflicting imported class: " + name);
            return;
        }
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
    global.getRealClass = value => {
        if (value === null || (typeof value !== "object" && typeof value !== "function")) return null;
        const descriptor = objectClasses.get(value);
        return descriptor === undefined && own(value, "__hostClass") ? value.__hostClass : descriptor;
    };
    global.log = (source, value) => { logs.push({level: "info", source: String(source), message: String(value)}); };
    global.print = value => global.log(modName + "/" + scriptName, value);
    global.newFloats = capacity => new Float32Array(capacity);
    const scripts = Object.freeze({
        log: global.log, newFloats: global.newFloats, getClass: global.getRealClass,
        runConsole(text) {
            try { return global.__formatScriptValue(global.eval(String(text))); }
            catch (error) { return String(error); }
        }
    });
    const scriptMods = Object.freeze({scripts, getScripts: () => scripts, hasScripts: () => scripts != null});
    objectClasses.set(scripts, classDescriptor("mindustry.mod.Scripts", false));
    objectClasses.set(scriptMods, classDescriptor("mindustry.mod.Mods", false));
    global.__scriptUtilities = scripts;

    // Arc single-method interfaces carry actual JS callbacks. Rust consumers use
    // JavaAdapter::call, so callback errors propagate through the host call.
    for (const [name, method, helper] of [
        ["java.lang.Runnable", "run", "run"],
        ["java.io.FileFilter", "accept", "fileFilter"],
        ["java.io.FilenameFilter", "accept", "filenameFilter"],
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
