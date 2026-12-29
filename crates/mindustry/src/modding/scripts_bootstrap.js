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
    // Packet listeners belong to the Scripts realm, not to a proxy that
    // may be collected between mod initialization and the first game packet.
    const clientPacketHandlers = [new Map(), new Map()];
    const serverPacketHandlers = [new Map(), new Map()];
    const logicDataHandlers = new Map();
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
            const result = Reflect.construct(ctor, args, new.target || ctor);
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
    // Source: Arc/arc-core/src/arc/struct/Seq.java
    const consume = (callback, ...args) =>
        typeof callback === "function" ? callback(...args) : callback.get(...args);
    const Seq = installClass("arc.struct.Seq", class {
        constructor(ordered = true) {
            this.ordered = typeof ordered === "boolean" ? ordered : true;
            this.items = Array.isArray(ordered) || ordered instanceof Seq ? Array.from(ordered) : [];
        }
        static with(...items) { return new Seq(items); }
        get size() { return this.items.length; }
        isEmpty() { return this.size === 0; }
        any() { return this.size !== 0; }
        get(index) {
            if (index < 0 || index >= this.size) throw new RangeError("Seq index " + index + " out of bounds");
            return this.items[index];
        }
        first() { return this.get(0); }
        peek() { return this.get(this.size - 1); }
        add(...values) { this.items.push(...values); return this; }
        addAll(values) { this.items.push(...values); return this; }
        clear() { this.items.length = 0; return this; }
        indexOf(item) { return this.items.indexOf(item); }
        remove(indexOrItem) {
            const indexed = typeof indexOrItem === "number";
            const index = indexed ? indexOrItem : this.indexOf(indexOrItem);
            if (index < 0 && !indexed) return false;
            const item = this.get(index);
            if (this.ordered) this.items.splice(index, 1);
            else {
                this.items[index] = this.items[this.size - 1];
                this.items.pop();
            }
            return indexed ? item : true;
        }
        each(callback) {
            for (let i = 0, n = this.size; i < n; i++) consume(callback, this.get(i));
        }
        find(predicate) {
            for (const item of this.items) if (consume(predicate, item)) return item;
            return null;
        }
        contains(item) {
            if (typeof item === "function") return this.items.some(value => item(value));
            return this.indexOf(item) >= 0;
        }
        count(predicate) {
            let n = 0;
            for (const item of this.items) if (consume(predicate, item)) n++;
            return n;
        }
        toArray() { return this.items.slice(); }
        [Symbol.iterator]() { return this.items[Symbol.iterator](); }
        toString() { return "[" + this.items.join(", ") + "]"; }
    }, false);
    global.Seq = Seq;
    // Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
    // Keep the builder, category and callback identities in the Scripts realm;
    // the native menu owns the widgets, not a second JS copy of preference values.
    let settingsMenu;
    function makeSettingsMenu(native) {
        const categories = new Seq();
        const call = (method, ...args) => global.__hostCall(native, method, ...args);
        class SettingsTable {
            constructor(id) {
                this.id = id;
                this.list = new Seq();
                this.rows = [];
            }
            getSettings() { return this.list; }
            addRow(kind, name, def, changed, min, max, step, formatter) {
                const dispatch = kind === "slider" ? value => {
                    const label = String(consume(formatter, value));
                    if (changed != null) consume(changed, value);
                    return label;
                } : changed == null ? null : value => consume(changed, value);
                const callback = dispatch == null ? null : global.__registerHostCallback(dispatch, "call");
                const row = [kind, name, def, callback, min, max, step, ""];
                const [title, description] = call("__default", row);
                const setting = {name, title, description, def, changed};
                if (kind === "slider") Object.assign(setting, {min, max, step, sp: formatter});
                this.list.add(setting);
                this.rows.push(row);
                if (this.id !== null) call("__addPref", this.id, row);
                this.rebuild();
                return setting;
            }
            checkPref(name, def, changed) { this.addRow("check", name, def, changed); }
            textPref(name, def, changed) { this.addRow("text", name, def, changed); }
            areaTextPref(name, def, changed) { this.addRow("area", name, def, changed); }
            sliderPref(name, def, min, max, step, formatter, changed) {
                if (typeof step !== "number") {
                    changed = formatter;
                    formatter = step;
                    step = 1;
                }
                return this.addRow("slider", name, def, changed, min, max, step, formatter);
            }
            rebuild() {
                // SliderSetting.add calls slider.change() every time the table is rebuilt.
                for (const row of this.rows) {
                    if (row[0] !== "slider") continue;
                    const value = call("__sliderValue", row[1], row[4], row[5], row[6]);
                    row[7] = global.__dispatchHostEvent(row[3], value);
                    if (this.id !== null) call("__sliderLabel", this.id, row[1], row[7]);
                }
            }
        }
        return {
            main: new SettingsTable(-1),
            game: new SettingsTable(0),
            graphics: new SettingsTable(1),
            sound: new SettingsTable(2),
            dev: new SettingsTable(3),
            getCategories() { return categories; },
            addCategory(name, icon, builder) {
                if (arguments.length === 2) {
                    builder = icon;
                    icon = null;
                }
                const table = new SettingsTable(null);
                consume(builder, table);
                table.id = categories.size + 4;
                call("__addCategory", name, icon == null || typeof icon === "string" ? icon : icon.name, table.rows);
                categories.add({name, icon, builder, table});
            },
            show() { call("show"); return this; },
            hide() { call("hide"); }
        };
    }
    // Source: Arc/arc-core/src/arc/math/geom/Point2.java
    // Source: Arc/arc-core/src/arc/math/geom/Vec2.java
    // Source: Arc/arc-core/src/arc/struct/IntSeq.java
    const coords = (x, y) => typeof x === "object" ? [x.x, x.y] : [x, y];
    const Point2 = global.Point2 = installClass("arc.math.geom.Point2", class {
        constructor(x = 0, y = 0) { this.set(x, y); }
        set(x, y) { [x, y] = coords(x, y); this.x = x | 0; this.y = y | 0; return this; }
        static pack(x, y) { return (x << 16) | (y & 65535); }
        static x(pos) { return pos >> 16; }
        static y(pos) { return (pos << 16) >> 16; }
        static unpack(pos) { return new Point2(Point2.x(pos), Point2.y(pos)); }
        pack() { return Point2.pack(this.x, this.y); }
        cpy() { return new Point2(this.x, this.y); }
        add(x, y) { [x, y] = coords(x, y); return this.set(this.x + x, this.y + y); }
        sub(x, y) { [x, y] = coords(x, y); return this.set(this.x - x, this.y - y); }
        dst2(x, y) { [x, y] = coords(x, y); return Math.fround((this.x - x) ** 2 + (this.y - y) ** 2); }
        dst(x, y) { return Math.fround(Math.sqrt(this.dst2(x, y))); }
        toString() { return "(" + this.x + ", " + this.y + ")"; }
    }, false);
    const Vec2 = global.Vec2 = installClass("arc.math.geom.Vec2", class {
        constructor(x = 0, y = 0) { this.set(x, y); }
        set(x, y) { [x, y] = coords(x, y); this.x = Math.fround(x); this.y = Math.fround(y); return this; }
        getX() { return this.x; }
        getY() { return this.y; }
        cpy() { return new Vec2(this.x, this.y); }
        setZero() { return this.set(0, 0); }
        add(x, y) { [x, y] = coords(x, y); return this.set(this.x + x, this.y + y); }
        sub(x, y) { [x, y] = coords(x, y); return this.set(this.x - x, this.y - y); }
        scl(x, y = x) { [x, y] = coords(x, y); return this.set(this.x * x, this.y * y); }
        dst2(x, y) {
            [x, y] = coords(x, y);
            const dx = Math.fround(this.x - x), dy = Math.fround(this.y - y);
            return Math.fround(Math.fround(dx * dx) + Math.fround(dy * dy));
        }
        dst(x, y) { return Math.fround(Math.sqrt(this.dst2(x, y))); }
        len2() { return this.dst2(0, 0); }
        len() { return Math.fround(Math.sqrt(this.len2())); }
        nor() { const len = this.len(); return len === 0 ? this : this.set(this.x / len, this.y / len); }
        toString() { return "(" + this.x + "," + this.y + ")"; }
    }, false);
    const IntSeq = global.IntSeq = installClass("arc.struct.IntSeq", class extends Seq {
        static with(...items) { return new IntSeq(items); }
        add(...items) { return super.add(...items.map(n => n | 0)); }
        toArray() { return Int32Array.from(this.items); }
    }, false);

    // Source: core/src/mindustry/io/TypeIO.java
    // Preserve the Java component type of empty arrays on a round trip.
    const arrayClasses = new WeakMap();
    const techNodes = new WeakMap();
    function decodeLogicData(raw) {
        if (!Array.isArray(raw)) return raw;
        const [kind, values] = raw;
        switch (kind) {
            case "Point2": return new Point2(...values);
            case "Vec2": return new Vec2(...values);
            case "IntSeq": return new IntSeq(values);
            case "byte[]": return Int8Array.from(values);
            case "int[]": return Int32Array.from(values);
            case "TechNode": {
                const node = {content: values[0]};
                techNodes.set(node, true);
                return node;
            }
            default: {
                const result = values.map(decodeLogicData);
                arrayClasses.set(result, kind);
                return result;
            }
        }
    }
    function encodeLogicData(value) {
        if (value === null || typeof value !== "object") return value;
        if (value instanceof IntSeq) return ["IntSeq", Array.from(value)];
        if (value instanceof Seq) return null;
        if (value instanceof Point2) return ["Point2", [value.x, value.y]];
        if (value instanceof Vec2) return ["Vec2", [value.x, value.y]];
        if (value instanceof Int8Array || value instanceof Uint8Array) return ["byte[]", Array.from(value)];
        if (value instanceof Int32Array) return ["int[]", Array.from(value)];
        if (techNodes.has(value)) return ["TechNode", [value.content]];
        if (Array.isArray(value)) return [arrayClasses.get(value) || "Object[]", value.map(encodeLogicData)];
        return value;
    }
    global.__dispatchLogicData = function (player, channel, raw) {
        const handlers = logicDataHandlers.get(channel);
        if (handlers === undefined) return;
        const value = decodeLogicData(raw);
        for (const handler of handlers) consume(handler, player, value);
    };
    global.__dispatchCustomPacket = function (player, type, binary, contents) {
        const handlers = (player === null ? clientPacketHandlers : serverPacketHandlers)[+binary].get(type);
        if (handlers === undefined) return;
        for (const handler of handlers) {
            if (player === null) consume(handler, contents);
            else consume(handler, player, contents);
        }
    };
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
        if (className === "arc.graphics.g2d.Draw") return new Set([
            "color", "colorl", "alpha", "getColorAlpha", "getColor", "mixcol", "getMixColor",
            "reset", "tint", "z", "rect", "scl", "blend"
        ]);
        if (className === "arc.graphics.g2d.Fill") return new Set([
            "rect", "crect", "circle", "square", "tri", "quad", "poly"
        ]);
        if (className === "arc.graphics.g2d.Lines") return new Set([
            "getStroke", "stroke", "line", "lineAngle", "circle", "poly", "square", "rect"
        ]);
        if (className === "arc.graphics.Color") return key === "graphics:Color"
            ? new Set(["new", "valueOf", "grays", "rgb"])
            : new Set(["cpy", "rgba", "toFloatBits", "set", "mul", "mulA", "lerp", "add", "sub", "inv"]);
        if (className === "arc.graphics.g2d.TextureRegion") return new Set(["scl", "found"]);
        if (className === "arc.graphics.g2d.TextureAtlas") return new Set(["find", "has", "white"]);
        if (className === "arc.Graphics") return new Set(["getWidth", "getHeight"]);
        if (className === "mindustry.core.Renderer") return new Set(["getDisplayScale"]);
        if (contentClasses.has(className)) return contentMethods;
        if (className === "arc.Input") return new Set(["mouseWorldX", "mouseWorldY"]);
        if (className === "mindustry.ui.builder.UiHotReload") return new Set(["show"]);
        if (className === "mindustry.ui.builder.MenuResult") return new Set([
            "wasCancelled", "is", "getString", "getFloat", "getBool"
        ]);
        if (className === "mindustry.game.Gamemode") return key === "singleton:Gamemode"
            ? new Set(["values", "valueOf"]) : new Set(["name", "ordinal", "apply", "description"]);
        if (key.startsWith("menu-values:")) return new Set([
            "get", "put", "putMissing", "remove", "containsKey", "containsValue", "clear", "isEmpty", "notEmpty"
        ]);
        if (className === "arc.Settings") return new Set([
            "get", "getDefault", "defaults", "has", "isModified", "put", "putInt", "putFloat",
            "remove", "toggle", "getBool", "getInt", "getLong", "getFloat", "getString"
        ]);
        if (className === "arc.util.I18NBundle") return new Set(["get", "has"]);
        if (className === "mindustry.core.World") return new Set(["tile", "tileWorld", "buildWorld"]);
        if (className === "mindustry.core.ContentLoader") return new Set(["getByName", "getByID", "getById"]);
        if (className === "mindustry.gen.Player") return new Set(["unit", "team", "core", "isLocal"]);
        if (className === "mindustry.gen.Bullet") return new Set(["isAdded", "rotation"]);
        if (key.startsWith("stack:")) return new Set(["copy"]);
        if (className === "mindustry.game.Schematic") return new Set([
            "name", "description", "hasCore", "findCore", "powerConsumption",
            "getSteamID", "steamTitle", "steamDescription", "steamTag"
        ]);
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
        if (className === "mindustry.net.Net") return new Set(["client", "server", "active"]);
        if (className === "mindustry.gen.Call") return new Set([
            "sendMessage", "clientPacketReliable", "clientPacketUnreliable", "serverPacketReliable",
            "serverPacketUnreliable", "clientBinaryPacketReliable", "clientBinaryPacketUnreliable",
            "serverBinaryPacketReliable", "serverBinaryPacketUnreliable",
            "clientLogicDataReliable", "clientLogicDataUnreliable"
        ]);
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
                    || key.startsWith("menu-result:") || key.startsWith("menu-values:")
                    || key.startsWith("gamemode:") || key.startsWith("stack:")
                ? (...args) => global.__hostCall(native, "toString", ...args)
                : () => String(className) + "{" + String(key) + "}"
        });
        const proxy = new Proxy(target, {
            get(object, property, receiver) {
                if (Reflect.has(object, property)) return Reflect.get(object, property, receiver);
                if (typeof property === "symbol") return Reflect.get(object, property, receiver);
                if (methods.has(String(property))) {
                    if (className === "mindustry.gen.Call" && property.startsWith("clientLogicData")) {
                        return (channel, value) => global.__hostCall(native, property, channel, encodeLogicData(value));
                    }
                    if (className === "mindustry.gen.Call" && property.includes("BinaryPacket")) {
                        return (...args) => {
                            args[args.length - 1] = Array.from(args[args.length - 1]);
                            return global.__hostCall(native, property, ...args);
                        };
                    }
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
        if (key.startsWith("command-position:")) {
            Object.setPrototypeOf(target, Vec2.prototype);
            delete target.toString;
        }
        if (key.startsWith("event:BlockBuildEndEvent:") || key.startsWith("event:ConfigEvent:")) {
            const field = key.startsWith("event:ConfigEvent:") ? "value" : "config";
            Object.defineProperty(target, field, {
                value: decodeLogicData(global.__hostGet(native, field))
            });
        }
        if (className === "mindustry.core.Renderer") {
            Object.defineProperty(target, "addCustomBackground", {value(name, render) {
                if (typeof render !== "function" && (render == null || typeof render.run !== "function")) {
                    throw new TypeError("Expected a Runnable");
                }
                const previous = global.__hostCall(native, "addCustomBackground", String(name),
                    typeof render === "function" ? render : () => render.run());
                if (previous !== null) global.__releaseHostCallback(previous);
            }});
        }
        if (className === "arc.graphics.Camera") {
            const position = new Vec2();
            Object.defineProperty(target, "position", {get() {
                return position.set(global.__hostGet(native, "x"), global.__hostGet(native, "y"));
            }});
        }
        if (key.startsWith("graphics:color:")) {
            Object.defineProperty(target, "toString", {value: () => global.__hostCall(native, "toString")});
        }
        if (className === "mindustry.ui.dialogs.SettingsMenuDialog") {
            if (settingsMenu === undefined) settingsMenu = makeSettingsMenu(native);
            Object.assign(target, settingsMenu);
        }
        if (className === "arc.Settings") {
            Object.defineProperty(target, "getBoolOnce", {value(name, run) {
                if (arguments.length === 1) return global.__hostCall(native, "getBoolOnce", name);
                if (!proxy.getBool(name, false)) {
                    if (typeof run === "function") run(); else run.run();
                    proxy.put(name, true);
                }
            }});
        }
        if (className === "mindustry.mod.Mods") {
            Object.defineProperties(target, {
                scripts: {value: scripts},
                getScripts: {value: () => scripts}
            });
        }
        if (className === "mindustry.core.NetClient" || className === "mindustry.core.NetServer") {
            if (className === "mindustry.core.NetServer") {
                Object.defineProperty(target, "addLogicDataHandler", {value(channel, handler) {
                    if (!logicDataHandlers.has(channel)) logicDataHandlers.set(channel, new Seq());
                    logicDataHandlers.get(channel).add(handler);
                }});
            }
            const maps = className === "mindustry.core.NetClient" ? clientPacketHandlers : serverPacketHandlers;
            const handlers = (binary, type) => {
                const map = maps[+binary];
                if (!map.has(type)) map.set(type, new Seq());
                return map.get(type);
            };
            Object.defineProperties(target, {
                addPacketHandler: {value(type, handler) { handlers(false, type).add(handler); }},
                getPacketHandlers: {value: type => handlers(false, type)},
                addBinaryPacketHandler: {value(type, handler) { handlers(true, type).add(handler); }},
                getBinaryPacketHandlers: {value: type => handlers(true, type)}
            });
        }
        if (className === "mindustry.logic.LVar") {
            Object.defineProperty(target, "toString", {value() {
                const value = proxy.isobj ? String(proxy.objval) : global.__hostCall(native, "__numberText");
                return proxy.name + ": " + value + (proxy.constant ? " [const]" : "");
            }});
        }
        if (key.startsWith("menu-values:")) {
            Object.defineProperties(target, {
                [Symbol.iterator]: {value: function* () {
                    for (const [key, value] of global.__hostCall(native, "__entries")) yield {key, value};
                }},
                each: {value(consumer) {
                    for (const {key, value} of proxy) {
                        if (typeof consumer === "function") consumer(key, value);
                        else consumer.get(key, value);
                    }
                }}
            });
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
        ["Draw", "arc.graphics.g2d.Draw"], ["Fill", "arc.graphics.g2d.Fill"],
        ["Lines", "arc.graphics.g2d.Lines"], ["Time", "arc.util.Time"],
        ["Layer", "mindustry.graphics.Layer"],
        ["UiHotReload", "mindustry.ui.builder.UiHotReload"],
        ["Team", "mindustry.game.Team"], ["Groups", "mindustry.gen.Groups"],
        ["Gamemode", "mindustry.game.Gamemode"],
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
    const Color = global.Color = installClass("arc.graphics.Color", function (...args) {
        return global.__hostRoot("Color").new(...args);
    }, false);
    for (const key of [
        "clear", "white", "black", "gray", "lightGray", "darkGray", "blue", "navy", "royal", "slate",
        "sky", "cyan", "teal", "green", "acid", "lime", "forest", "olive", "yellow", "gold", "goldenrod",
        "orange", "brown", "tan", "brick", "red", "scarlet", "crimson", "coral", "salmon", "pink",
        "magenta", "purple", "violet", "maroon", "valueOf", "grays", "rgb"
    ]) Object.defineProperty(Color, key, {get: () => global.__hostRoot("Color")[key]});
    packagePath(["arc", "graphics"]).Blending = global.Blending = Object.freeze({
        normal: "normal", additive: "additive", disabled: "disabled"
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
