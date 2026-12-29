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
    // Source: Arc/arc-core/src/arc/util/Align.java
    const Align = installClass("arc.util.Align", class {
        static isLeft(align) { return (align & Align.left) !== 0; }
        static isRight(align) { return (align & Align.right) !== 0; }
        static isTop(align) { return (align & Align.top) !== 0; }
        static isBottom(align) { return (align & Align.bottom) !== 0; }
        static isCenterVertical(align) { return (align & (Align.top | Align.bottom)) === 0; }
        static isCenterHorizontal(align) { return (align & (Align.left | Align.right)) === 0; }
        static toString(align) {
            const vertical = Align.isTop(align) ? "top" : Align.isBottom(align) ? "bottom" : "center";
            const horizontal = Align.isLeft(align) ? "left" : Align.isRight(align) ? "right" : "center";
            return vertical + "," + horizontal;
        }
    }, false);
    Object.assign(Align, {
        center: 1, top: 2, bottom: 4, left: 8, right: 16,
        topLeft: 10, topRight: 18, bottomLeft: 12, bottomRight: 20
    });
    global.Align = Align;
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
        set(index, value) {
            if (arguments.length === 1) {
                if (index !== this) this.items.splice(0, this.size, ...index);
                return;
            }
            this.get(index);
            this.items[index] = value;
        }
        insert(index, value) {
            if (index < 0 || index > this.size) throw new RangeError("Seq index " + index + " out of bounds");
            if (this.ordered) this.items.splice(index, 0, value);
            else {
                this.items.push(this.items[index]);
                this.items[index] = value;
            }
        }
        swap(first, second) {
            const value = this.get(first);
            this.items[first] = this.get(second);
            this.items[second] = value;
        }
        reverse() { this.items.reverse(); return this; }
        add(...values) { this.items.push(...values); return this; }
        addAll(values) { this.items.push(...values); return this; }
        clear() { this.items.length = 0; return this; }
        indexOf(item) { return this.items.indexOf(item); }
        remove(indexOrItem) {
            const indexed = typeof indexOrItem === "number";
            const index = indexed ? indexOrItem : typeof indexOrItem === "function"
                ? this.items.findIndex(item => indexOrItem(item)) : this.indexOf(indexOrItem);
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
    // Source: core/src/mindustry/entities/comp/PosComp.java
    function bindPosition(target, native) {
        for (const method of ["getX", "getY", "tileX", "tileY", "tileOn", "buildOn", "blockOn", "floorOn", "onSolid"]) {
            Object.defineProperty(target, method, {value: () => global.__hostCall(native, method)});
        }
        for (const method of ["set", "trns"]) {
            Object.defineProperty(target, method, {value(x, y) {
                if (arguments.length === 1) {
                    const point = x;
                    if (point[Symbol.toStringTag] === "mindustry.world.Tile") {
                        x = point.drawx();
                        y = point.drawy();
                    } else if (nativeObjects.has(point) && point[Symbol.toStringTag] === "arc.math.geom.Vec2"
                            || !nativeObjects.has(point) && typeof point.getX !== "function") {
                        x = point.x;
                        y = point.y;
                    } else {
                        x = point.getX();
                        y = point.getY();
                    }
                }
                return global.__hostCall(native, method, x, y);
            }});
        }
    }
    // Source: core/src/mindustry/entities/comp/TimerComp.java, arc/util/Interval.java
    function bindTimer(target, native) {
        const call = (method, ...args) => global.__hostCall(native, method, ...args);
        // Rhino exposes the public Interval field and timer(index, interval)
        // under the same name. Both use the allocation's original slots.
        const timer = (...args) => args.length === 0 ? timer : call("timer", ...args);
        timer.get = (...args) => args.length === 1
            ? call("__timerGet", 0, args[0]) : call("__timerGet", ...args);
        timer.check = (index, interval) => call("__timerCheck", index, interval);
        timer.reset = (index, interval) => call("__timerReset", index, interval);
        timer.clear = () => call("__timerClear");
        timer.getTime = index => call("__timerGetTime", index);
        let times;
        timer.getTimes = () => times ??= new Proxy(new Array(call("__timerLength")).fill(0), {
            get(array, key, receiver) {
                if (typeof key === "string" && /^-?[0-9]+$/.test(key)) return call("__timerSlot", Number(key));
                return Reflect.get(array, key, receiver);
            },
            set(array, key, value) {
                if (typeof key !== "string" || !/^-?[0-9]+$/.test(key)) return false;
                call("__timerSlot", Number(key), value);
                return true;
            }
        });
        Object.defineProperty(target, "timer", {value: timer});
    }

    // Source: core/src/mindustry/entities/EntityGroup.java
    // One scratch result per native group, even if the JS receiver is collected.
    const groupIntersections = new Map();
    function bindGroup(target, proxy, native, key) {
        const call = (method, ...args) => global.__hostCall(native, method, ...args);
        Object.defineProperties(target, {
            [Symbol.iterator]: {value: function* () {
                for (let i = 0; i < proxy.size(); i++) yield proxy.index(i);
            }},
            iterator: {value() {
                let index = 0;
                return {
                    hasNext: () => index < proxy.size(),
                    next: () => proxy.index(index++)
                };
            }},
            each: {value(first, second) {
                call("__begin");
                for (let item; (item = call("__next")) !== null;) {
                    if (second === undefined) consume(first, item);
                    else if (consume(first, item)) consume(second, call("__current"));
                }
            }},
            checkIDCollisions: {value() {
                const ids = new Set(), duplicates = new Seq();
                proxy.each(item => {
                    if (ids.has(item.id)) duplicates.add(item);
                    else ids.add(item.id);
                });
                return duplicates;
            }},
            copy: {value(out = new Seq()) { return out.addAll(call("toArray")); }},
            find: {value(predicate) { return proxy.rawSeq().find(predicate); }},
            count: {value(predicate) { return proxy.rawSeq().count(predicate); }},
            contains: {value(predicate) { return proxy.rawSeq().contains(predicate); }},
            intersect: {value(x, y, width, height, callback) {
                const values = call("__intersect", x, y, width, height);
                if (callback === undefined) {
                    if (!groupIntersections.has(key)) groupIntersections.set(key, new Seq());
                    return groupIntersections.get(key).clear().addAll(values);
                }
                if (objectClasses.get(callback) === "arc.func.Boolf") {
                    for (const value of values) if (consume(callback, value)) return true;
                    return false;
                }
                for (const value of values) consume(callback, value);
            }},
            toString: {value() { return proxy.rawSeq().toString(); }}
        });
    }
    // Source: Arc/arc-core/src/arc/input/{KeyCode,KeyBind}.java
    // Source: core/src/mindustry/input/Binding.java
    // A realm is created before it has an application scope. Resolve the enum and
    // Binding constants on first use, keeping the actual values in KeyBind.all.
    const inputCall = (method, ...args) => global.__hostCall(global.Core.input, method, ...args);
    const KeyCodeClass = installClass("arc.input.KeyCode", class {
        constructor(name, ordinal, value, type, axis, displayName) {
            this.name = () => name;
            this.ordinal = () => ordinal;
            this.value = value;
            this.type = type;
            this.axis = axis;
            this._displayName = displayName;
        }
        getName() { return this._displayName; }
        toString() { return this.getName(); }
        static values() { return this.all.slice(); }
        static valueOf(name) {
            const code = this.all.find(code => code.name() === name);
            if (code === undefined) throw new Error("No such KeyCode: " + name);
            return code;
        }
        static byOrdinal(id) {
            if (id < 0 || id >= this.all.length) throw new RangeError("Invalid key code: " + id);
            return this.all[id];
        }
    }, false);
    const keyType = {};
    const keyTypes = ["key", "mouse", "controller", "scroll"].map((name, ordinal) =>
        keyType[name] = Object.freeze({name: () => name, ordinal: () => ordinal, toString: () => name}));
    keyType.values = () => keyTypes.slice();
    KeyCodeClass.KeyType = Object.freeze(keyType);
    function loadKeyCodes() {
        if (own(KeyCodeClass, "all")) return;
        const codes = inputCall("__keyCodes");
        KeyCodeClass.all = codes.map(([name, value, type, axis, displayName], ordinal) => {
            const code = Object.freeze(new KeyCodeClass(name, ordinal, value, keyType[type], axis, displayName));
            Object.defineProperty(KeyCodeClass, name, {value: code, enumerable: true});
            return code;
        });
        KeyCodeClass.numbers = Array.from({length: 10}, (_, i) => KeyCodeClass["num" + i]);
    }
    const KeyCode = global.KeyCode = packages.arc.input.KeyCode = new Proxy(KeyCodeClass, {
        get(target, property, receiver) {
            if (property !== "prototype" && property !== "__hostClass") loadKeyCodes();
            return Reflect.get(target, property, receiver);
        }
    });
    const encodeAxis = axis => axis instanceof KeyCode ? [axis.ordinal()]
        : axis.key !== null ? [axis.key.ordinal()] : [axis.min.ordinal(), axis.max.ordinal()];
    const decodeAxis = keys => new KeyBind.Axis(...keys.map(id => KeyCode.byOrdinal(id)));
    let allBindings;
    const KeyBind = global.KeyBind = installClass("arc.input.KeyBind", class {
        constructor(id, name, defaultValue, category) {
            this._id = id;
            this.name = name;
            this.defaultValue = defaultValue;
            this.category = category;
        }
        get value() {
            const keys = inputCall("__bindingValue", this._id);
            if (this._value !== undefined && this._value.matches(keys)) return this._value;
            return this._attach(decodeAxis(keys));
        }
        _attach(axis) {
            if (this._value !== undefined) this._value._owners.delete(this);
            this._value = axis;
            axis._owners.add(this);
            return axis;
        }
        set value(axis) {
            inputCall("__setBinding", this._id, encodeAxis(axis));
            this._attach(axis);
        }
        save() { inputCall("__saveBinding", this._id); }
        load() { inputCall("__loadBinding", this._id); }
        resetToDefault() { inputCall("__resetBinding", this._id); }
        unset() { this.value = new KeyBind.Axis(KeyCode.unset); }
        isUnset() { return this.value.key === KeyCode.unset; }
        isDefault() { return this.value.matches(encodeAxis(this.defaultValue)); }
        static get all() {
            loadBindings();
            return allBindings;
        }
        static add(name, defaultValue, category = null) {
            loadBindings();
            const id = inputCall("__addBinding", name, category, defaultValue instanceof KeyBind.Axis,
                encodeAxis(defaultValue));
            const binding = new KeyBind(id, name, defaultValue, category);
            allBindings.add(binding);
            return binding;
        }
        static resetAll() { inputCall("__resetBindings"); }
    }, false);
    installClass("arc.input.KeyBind.Axis", class {
        constructor(first, second) {
            this._owners = new Set();
            this._key = second === undefined ? first : null;
            this._min = second === undefined ? null : first;
            this._max = second === undefined ? null : second;
        }
        get key() { return this._key; }
        get min() { return this._min; }
        get max() { return this._max; }
        set key(code) { this._set("_key", code); }
        set min(code) { this._set("_min", code); }
        set max(code) { this._set("_max", code); }
        _set(field, code) {
            // A controls-dialog rebind replaces the Axis. A retained reference
            // to the old Axis must no longer change that binding.
            const owners = Array.from(this._owners).filter(owner => owner.value === this);
            this[field] = code;
            for (const owner of owners) inputCall("__setBinding", owner._id, encodeAxis(this));
        }
        matches(keys) {
            return keys.length === 1 ? this.key === KeyCode.byOrdinal(keys[0])
                : this.min === KeyCode.byOrdinal(keys[0]) && this.max === KeyCode.byOrdinal(keys[1]);
        }
        equals(other) {
            return other instanceof KeyBind.Axis && this.key === other.key
                && this.min === other.min && this.max === other.max;
        }
    }, false);
    const BindingClass = installClass("mindustry.input.Binding", class {
        static init() { loadBindings(); }
    }, false);
    function loadBindings() {
        if (allBindings !== undefined) return;
        const entries = inputCall("__bindings");
        allBindings = new Seq(entries.map(([name, category, axis, keys, field], id) => {
            const value = axis ? decodeAxis(keys) : KeyCode.byOrdinal(keys[0]);
            const binding = new KeyBind(id, name, value, category);
            if (field !== null) BindingClass[field] = binding;
            return binding;
        }));
    }
    global.Binding = packages.mindustry.input.Binding = new Proxy(BindingClass, {
        get(target, property, receiver) {
            if (property !== "prototype" && property !== "__hostClass") loadBindings();
            return Reflect.get(target, property, receiver);
        }
    });
    // Source: Arc/arc-core/src/arc/scene/ui/layout/Scl.java
    const Scl = global.Scl = installClass("arc.scene.ui.layout.Scl", class {
        static scl(amount = 1) { return Math.fround(amount * global.__hostRoot("__uiScale")); }
    }, false);
    // Source: Arc/arc-core/src/arc/scene/style/BaseDrawable.java
    const drawableSizes = ["LeftWidth", "RightWidth", "TopHeight", "BottomHeight", "MinWidth", "MinHeight"];
    const BaseDrawable = global.BaseDrawable = installClass("arc.scene.style.BaseDrawable", class {
        constructor(copy = null) {
            this._name = copy instanceof BaseDrawable ? copy.getName() : null;
            for (const field of drawableSizes) this["_" + field] = copy ? copy["get" + field]() : 0;
        }
        draw() {}
        getName() { return this._name; }
        setName(name) { this._name = name; }
        imageSize() { return this.getMinWidth(); }
        toString() { return this._name === null ? "class " + objectClasses.get(this) : this._name; }
    }, true);
    for (const field of drawableSizes) {
        BaseDrawable.prototype["get" + field] = function () { return this["_" + field]; };
        BaseDrawable.prototype["set" + field] = function (value) { this["_" + field] = Math.fround(value); };
    }
    // Source: Arc/arc-core/src/arc/scene/style/TextureRegionDrawable.java
    // Source: core/src/mindustry/ui/Fonts.java (getGlyph)
    const TextureRegionDrawable = global.TextureRegionDrawable = installClass(
        "arc.scene.style.TextureRegionDrawable", class extends BaseDrawable {
            constructor(region = null, scale = 1) {
                const copy = region instanceof TextureRegionDrawable;
                super(copy ? region : null);
                this.scale = scale;
                this._tint = null;
                this._glyph = null;
                this.region = null;
                if (arguments.length !== 0) this.setRegion(copy ? region.getRegion() : region);
            }
            getRegion() { return this.region; }
            setRegion(region) {
                this.region = region;
                this.setMinWidth(Scl.scl(this.scale * region.width));
                this.setMinHeight(Scl.scl(this.scale * region.height));
            }
            set(region) { this.setRegion(region); return this; }
            imageSize() {
                if (this._glyph === null) return this.region.width;
                return Math.fround(Math.max(this._glyph.width, this._glyph.height) / Scl.scl());
            }
            tint(...args) {
                const copy = new TextureRegionDrawable(this.region);
                copy._tint = new global.Color(...args);
                return copy;
            }
            draw(x, y, ...args) {
                const draw = global.Draw;
                const transformed = args.length === 7;
                let [ox, oy, w, h, sx, sy, rotation] = transformed
                    ? args : [0, 0, args[0], args[1], 1, 1, 0];
                if (this._tint !== null) draw.color(this._tint.cpy().mul(draw.getColor()));
                if (this._glyph !== null) {
                    const g = this._glyph;
                    x = Math.trunc(x + w * sx / 2 - g.width / 2);
                    y = Math.trunc(y + h * sy / 2 - g.height / 2);
                    w = g.width;
                    h = g.height;
                    ox = w / 2;
                    oy = h / 2;
                }
                if (transformed) draw.rect(this.region, x + w / 2, y + h / 2, w * sx, h * sy, ox, oy, rotation);
                else draw.rect(this.region, x + w / 2, y + h / 2, w, h);
            }
        }, true);
    const Icon = installClass("mindustry.gen.Icon", class {}, false);
    const Iconc = installClass("mindustry.gen.Iconc", class {}, false);
    class IconMap extends Map {
        get(key, def = null) { return this.has(key) ? super.get(key) : def; }
        containsKey(key) { return this.has(key); }
        put(key, value) { const previous = this.get(key); this.set(key, value); return previous; }
    }
    // AssetsProcess emits texture-backed chars on Iconc only. They are not
    // registered in the two font glyph maps or the Icon.icons drawable map.
    let textureIconsLoaded = false;
    function loadTextureIcons() {
        const entries = global.__hostRoot("__textureIconCodes");
        const keywords = new Set(("abstract assert boolean break byte case catch char class const continue default " +
            "do double else enum extends final finally float for goto if implements import instanceof int interface " +
            "long native new package private protected public return short static strictfp super switch synchronized " +
            "this throw throws transient try void volatile while true false null _").split(" "));
        for (const [region, code] of entries) {
            let name = region.replace(/[-_]+(.)/g, (_, ch) => ch.toUpperCase()).replace(/Medium|Icon|Ui/g, "");
            if (keywords.has(name)) name += "i";
            Iconc[name] = code;
        }
        textureIconsLoaded = true;
    }
    let glyphNames;
    function loadIconCodes() {
        if (own(Icon, "icons")) return;
        const codes = global.__hostRoot("__iconCodes");
        glyphNames = codes.map(entry => entry[0]);
        Icon.icons = new IconMap();
        Iconc.codes = new IconMap();
        Iconc.codeToName = new IconMap();
        Iconc.all = codes.map(entry => entry[1]).join("");
        for (const [name, code] of codes) {
            Iconc[name] = code;
            Iconc.codes.set(name, code.charCodeAt(0));
            Iconc.codeToName.set(code.charCodeAt(0), name);
            Icon[name] = Icon[name + "Small"] = null;
        }
    }
    // UI.loadSync populates the same Icon.icons map that early scripts
    // can already hold. The generated list is independent of Iconc.codes.
    global.__loadUiIcons = Icon.load = function () {
        loadIconCodes();
        const atlas = global.Core.atlas;
        for (const name of glyphNames) {
            for (const field of [name + "Small", name]) {
                const region = atlas.find("font-icon-" + field);
                const drawable = new TextureRegionDrawable(region);
                drawable._glyph = {name: field, width: region.width, height: region.height};
                const size = Math.max(region.width, region.height);
                drawable.setMinWidth(size);
                drawable.setMinHeight(size);
                Icon[field] = drawable;
            }
            Icon.icons.set(name, Icon[name]);
            Icon.icons.set(name + "Small", Icon[name + "Small"]);
        }
    };
    let errorDrawable;
    function uiIcon(name, def) {
        const icons = global.Icon.icons;
        if (icons.containsKey(name)) return icons.get(name);
        if (def !== undefined) return uiIcon(def);
        return errorDrawable ??= new TextureRegionDrawable(global.Core.atlas.find("error"));
    }
    for (const cls of [Icon, Iconc]) {
        const name = cls.__hostClass.name.split(".").pop();
        global[name] = packages.mindustry.gen[name] = new Proxy(cls, {
            get(target, property, receiver) {
                if (property !== "prototype" && property !== "__hostClass") loadIconCodes();
                if (target === Iconc && !textureIconsLoaded && typeof property === "string"
                    && !Reflect.has(target, property)) loadTextureIcons();
                return Reflect.get(target, property, receiver);
            }
        });
    }
    // Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
    // Keep the builder, category and callback identities in the Scripts realm;
    // the native menu owns the widgets, not a second JS copy of preference values.
    let settingsMenu;
    const menuCall = (method, ...args) => global.__hostCall(global.Vars.ui.settings, method, ...args);
    const settingsClass = "mindustry.ui.dialogs.SettingsMenuDialog";
    const SettingsMenuDialog = global.SettingsMenuDialog = installClass(settingsClass, class {}, false);
    const SettingsTable = installClass(settingsClass + ".SettingsTable", class {
        constructor(id = null) {
            this.id = id;
            this.list = id === null ? new Seq() : null;
            this.rows = [];
        }
        getSettings() {
            if (this.list === null) {
                const entries = menuCall("__builtins", this.id);
                this.list = new Seq(entries.map(row => {
                    const [kind, name, def, changed, min, max, step, label, title, description, source] = row;
                    const cls = settingClasses[kind];
                    const setting = Object.create(cls.prototype);
                    objectClasses.set(setting, cls.__hostClass.name);
                    Object.assign(setting, {kind, name, def, changed, min, max, step, title, description, source});
                    if (kind === "slider") setting.sp = {get: value => menuCall("__formatSlider", source, value)};
                    return setting;
                }));
            }
            return this.list;
        }
        pref(setting) {
            this.getSettings().add(setting);
            this.rebuild();
        }
        addRow(setting) {
            this.getSettings().add(setting);
            global.Core.settings.defaults(setting.name, setting.def);
            this.rebuild();
            return setting;
        }
        checkPref(name, def, changed) { this.addRow(new SettingsTable.CheckSetting(name, def, changed)); }
        textPref(name, def, changed) { this.addRow(new SettingsTable.TextSetting(name, def, changed)); }
        areaTextPref(name, def, changed) { this.addRow(new SettingsTable.AreaTextSetting(name, def, changed)); }
        sliderPref(name, def, min, max, step, formatter, changed) {
            if (typeof step !== "number") {
                changed = formatter;
                formatter = step;
                step = 1;
            }
            return this.addRow(new SettingsTable.SliderSetting(name, def, min, max, step, formatter, changed));
        }
        rebuild() {
            // Use the actual Seq: mods can move or remove a Setting before rebuilding.
            this.rows = this.getSettings().items.map(setting => setting._row());
            if (this.id !== null) menuCall("__rebuild", this.id, this.rows);
        }
    }, false);
    const SettingClass = installClass(settingsClass + ".SettingsTable.Setting", class {
        constructor(name) {
            this.name = name;
            [this.title, this.description] = menuCall("__title", name);
        }
        _row() {
            const {kind, name, def, min, max, step, title, description, source} = this;
            if (source == null && this._callback == null && (kind === "slider" || this.changed != null)) {
                const dispatch = value => {
                    const label = kind === "slider" ? String(consume(this.sp, value)) : undefined;
                    if (this.changed != null) consume(this.changed, value);
                    return label;
                };
                this._callback = global.__registerHostCallback(dispatch, "call");
            }
            let label = "";
            if (kind === "slider") {
                // SliderSetting.add calls slider.change() on every rebuild.
                const value = menuCall("__sliderValue", name, min, max, step);
                label = source == null ? global.__dispatchHostEvent(this._callback, value) : this.sp.get(value);
            }
            return [kind, name, def, this._callback ?? null, min, max, step, label, title, description, source];
        }
    }, true);
    const settingClasses = {};
    settingClasses.check = installClass(settingsClass + ".SettingsTable.CheckSetting", class extends SettingClass {
        constructor(name, def, changed = null) {
            super(name);
            Object.assign(this, {kind: "check", def, changed});
        }
    }, true);
    settingClasses.slider = installClass(settingsClass + ".SettingsTable.SliderSetting", class extends SettingClass {
        constructor(name, def, min, max, step, sp, changed = null) {
            super(name);
            Object.assign(this, {kind: "slider", def, min, max, step, sp, changed});
        }
    }, true);
    settingClasses.text = installClass(settingsClass + ".SettingsTable.TextSetting", class extends SettingClass {
        constructor(name, def, changed = null) {
            super(name);
            Object.assign(this, {kind: "text", def, changed});
        }
    }, true);
    settingClasses.area = installClass(settingsClass + ".SettingsTable.AreaTextSetting", class extends settingClasses.text {
        constructor(name, def, changed = null) {
            super(name, def, changed);
            this.kind = "area";
        }
    }, true);
    installClass(settingsClass + ".SettingsCategory", class {
        constructor(name, icon, builder) {
            this._name = name;
            this._icon = icon;
            this.builder = builder;
            this._table = new SettingsTable();
            consume(builder, this.table);
        }
        get name() { return this._name; }
        set name(value) { this._name = value; this._changed(); }
        get icon() { return this._icon; }
        set icon(value) { this._icon = value; this._changed(); }
        get table() { return this._table; }
        set table(value) { this._table = value; this._changed(); }
        _changed() {
            if (settingsMenu !== undefined && settingsMenu.getCategories().contains(this))
                settingsMenu.rebuildMenu();
        }
    }, false);
    // Source: Arc/arc-core/src/arc/scene/ui/Image.java (layout, draw)
    // Source: Arc/arc-core/src/arc/util/Scaling.java (fit)
    function drawSettingsIcon(icon, [x, y, width, height]) {
        const f = Math.fround, w = icon.getMinWidth(), h = icon.getMinHeight();
        const scale = f(f(height / width) > f(h / w) ? width / w : height / h);
        const imageWidth = f(w * scale), imageHeight = f(h * scale);
        const imageX = f(width / 2 - imageWidth / 2) | 0;
        const imageY = f(height / 2 - imageHeight / 2) | 0;
        icon.draw(f(x + imageX), f(y + imageY), imageWidth, imageHeight);
    }
    function makeSettingsMenu(native) {
        const categories = new Seq();
        const call = (method, ...args) => global.__hostCall(native, method, ...args);
        let nextTable = 4;
        function rebuildMenu() {
            call("__categories", categories.items.map(({table, name, icon}) => {
                if (table.id === null) table.id = nextTable++;
                // Keep the actual Drawable alive with the menu's Image, including
                // JavaAdapter overrides, changes to its region and custom sizing.
                const drawable = icon == null ? null : bounds => drawSettingsIcon(icon, bounds);
                return [table.id, name, drawable, table.rows];
            }));
        }
        // The Java category Seq is live; changing its order does not invoke
        // the per-category builder or re-run slider callbacks.
        for (const method of ["add", "addAll", "remove", "clear", "set", "insert", "swap", "reverse"]) {
            Object.defineProperty(categories, method, {value(...args) {
                const result = Seq.prototype[method].apply(this, args);
                rebuildMenu();
                return result;
            }});
        }
        return {
            main: new SettingsTable(-1),
            game: new SettingsTable(0),
            graphics: new SettingsTable(1),
            sound: new SettingsTable(2),
            dev: new SettingsTable(3),
            getCategories() { return categories; },
            rebuildMenu,
            addCategory(name, icon, builder) {
                if (arguments.length === 2) {
                    builder = icon;
                    icon = null;
                }
                if (typeof icon === "string") icon = new TextureRegionDrawable(global.Core.atlas.find(icon));
                categories.add(new SettingsMenuDialog.SettingsCategory(name, icon, builder));
            },
            show() { rebuildMenu(); call("show"); return this; },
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
    const BuildingBox = installClass("mindustry.io.TypeIO.BuildingBox", class {
        constructor(pos) { this.pos = pos | 0; }
        unbox() { return global.Vars.world.build(this.pos); }
        toString() { return "BuildingBox{pos=" + this.pos + "}"; }
    }, false);
    const UnitBox = installClass("mindustry.io.TypeIO.UnitBox", class {
        constructor(id) { this.id = id | 0; }
        unbox() { return global.Groups.unit.getByID(this.id); }
        toString() { return "UnitBox{id=" + this.id + "}"; }
    }, false);
    global.TypeIO = packages.mindustry.io.TypeIO;
    // Preserve the Java component type of empty arrays on a round trip.
    const arrayClasses = new WeakMap();
    const techNodes = new WeakMap();
    function decodeLogicData(raw) {
        if (!Array.isArray(raw)) return raw;
        const [kind, values] = raw;
        switch (kind) {
            case "BuildingBox": return new BuildingBox(...values);
            case "UnitBox": return new UnitBox(...values);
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
        if (value instanceof BuildingBox) return ["BuildingBox", [value.pos]];
        if (value instanceof UnitBox) return ["UnitBox", [value.id]];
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
    const BlockPlan = installClass("mindustry.game.Teams.BlockPlan", function (x, y, rotation, block, config) {
        return global.__hostCall(global.__hostRoot("BlockPlan"), "new", x, y, rotation, block, encodeLogicData(config));
    }, false);
    global.Teams = packages.mindustry.game.Teams;
    const GameState = global.GameState = packagePath(["mindustry", "core", "GameState"]);
    Object.defineProperty(GameState, "State", {get: () => global.__hostRoot("GameState.State")});
    global.__dispatchLogicData = function (player, channel, raw) {
        const handlers = logicDataHandlers.get(channel);
        if (handlers === undefined) return;
        const value = decodeLogicData(raw);
        for (const handler of handlers) consume(handler, player, value);
    };
    function packetHandlers(native, binary, type) {
        const handlers = new Seq();
        const ids = new Map();
        const changed = () => {
            for (const [handler, id] of ids) {
                if (!handlers.items.includes(handler)) {
                    ids.delete(handler);
                    global.__releaseHostCallback(id);
                }
            }
            const callbacks = handlers.items.map(handler => {
                if (!ids.has(handler)) ids.set(handler, global.__registerHostCallback(handler, "get"));
                return ids.get(handler);
            });
            global.__hostCall(native, "__packetHandlers", binary, type, callbacks);
        };
        for (const method of ["add", "addAll", "remove", "clear", "set", "insert", "swap", "reverse"]) {
            Object.defineProperty(handlers, method, {value(...args) {
                const result = Seq.prototype[method].apply(this, args);
                changed();
                return result;
            }});
        }
        return handlers;
    }
    global.__dispatchCustomPacket = function (id, player, contents) {
        const handler = eventCallbacks.get(id).value;
        if (player === null) consume(handler, contents);
        else consume(handler, player, contents);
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
    // Source: core/src/mindustry/graphics/MultiPacker.java
    const PageType = {};
    PageType.all = ["main", "environment", "ui", "rubble"].map((name, ordinal) => {
        const type = {name: () => name, ordinal: () => ordinal, toString: () => name,
            width: 4096, height: name === "rubble" ? 2048 : 4096};
        PageType[name] = type;
        return type;
    });
    PageType.values = () => PageType.all.slice();
    PageType.valueOf = name => {
        const type = PageType.all.find(page => page.name() === name);
        if (type === undefined) throw new Error("No such PageType: " + name);
        return type;
    };
    packagePath(["mindustry", "graphics"]).MultiPacker = global.MultiPacker =
        Object.freeze({PageType: Object.freeze(PageType)});
    // Source: Arc/arc-core/src/arc/graphics/g2d/PixmapRegion.java
    const Pixmap = global.Pixmap = installClass("arc.graphics.Pixmap", function (...args) {
        if (ArrayBuffer.isView(args[0])) args[0] = Array.from(args[0]);
        return global.__hostRoot("Pixmap").new(...args);
    }, false);
    Pixmap.blend = (src, dst) => global.__hostCall(global.__hostRoot("Pixmap"), "blend", src, dst);
    Pixmap.empty = pixel => global.__hostCall(global.__hostRoot("Pixmap"), "empty", pixel);
    // Pixmap.pixels is a direct buffer, not a copy. Slices and duplicates have
    // their own positions but all address the original RGBA page.
    const byteOrder = name => Object.freeze({toString: () => name});
    const ByteOrder = packagePath(["java", "nio"]).ByteOrder = Object.freeze({
        BIG_ENDIAN: byteOrder("BIG_ENDIAN"), LITTLE_ENDIAN: byteOrder("LITTLE_ENDIAN"),
        nativeOrder: () => new Uint8Array(new Uint16Array([1]).buffer)[0]
            ? ByteOrder.LITTLE_ENDIAN : ByteOrder.BIG_ENDIAN
    });
    const bufferRange = (offset, length, size) => {
        if (offset < 0 || length < 0 || offset + length > size)
            throw new RangeError("Buffer index out of bounds");
    };
    class PixmapBuffer {
        constructor(owner, offset, size, readOnly = false) {
            this.owner = owner;
            this.offset = offset;
            this.capacityValue = this.limitValue = size;
            this.positionValue = 0;
            this.markValue = -1;
            this.orderValue = ByteOrder.BIG_ENDIAN;
            this.readOnly = readOnly;
        }
        isDirect() { return true; }
        isReadOnly() { return this.readOnly; }
        hasArray() { return false; }
        capacity() { return this.capacityValue; }
        remaining() { return this.limitValue - this.positionValue; }
        hasRemaining() { return this.positionValue < this.limitValue; }
        mark() { this.markValue = this.positionValue; return this; }
        reset() {
            if (this.markValue < 0) throw new Error("InvalidMarkException");
            this.positionValue = this.markValue;
            return this;
        }
        rewind() { this.positionValue = 0; this.markValue = -1; return this; }
        flip() { this.limitValue = this.positionValue; return this.rewind(); }
        clear() { this.limitValue = this.capacityValue; return this.rewind(); }
        position(value) {
            if (value === undefined) return this.positionValue;
            value |= 0;
            bufferRange(value, 0, this.limitValue);
            if (this.markValue > value) this.markValue = -1;
            this.positionValue = value;
            return this;
        }
        limit(value) {
            if (value === undefined) return this.limitValue;
            value |= 0;
            bufferRange(value, 0, this.capacityValue);
            if (this.markValue > value) this.markValue = -1;
            this.positionValue = Math.min(value, this.positionValue);
            this.limitValue = value;
            return this;
        }
        order(value) {
            if (value === undefined) return this.orderValue;
            this.orderValue = value;
            return this;
        }
        duplicate() {
            const view = new PixmapBuffer(this.owner, this.offset, this.capacityValue, this.readOnly);
            view.markValue = this.markValue;
            view.positionValue = this.positionValue;
            view.limitValue = this.limitValue;
            return view;
        }
        asReadOnlyBuffer() {
            const view = this.duplicate();
            view.readOnly = true;
            return view;
        }
        slice(index = this.positionValue, length = this.remaining()) {
            bufferRange(index, length, this.limitValue);
            return new PixmapBuffer(this.owner, this.offset + index, length, this.readOnly);
        }
        compact() {
            const length = this.remaining();
            this.write(0, this.read(this.positionValue, length));
            return this.clear().position(length);
        }
        read(at, count) {
            bufferRange(at, count, this.limitValue);
            const start = this.offset + at;
            return global.__hostCall(this.owner, "__getBytes", start, start + count);
        }
        write(at, data) {
            if (this.readOnly) throw new Error("ReadOnlyBufferException");
            bufferRange(at, data.length, this.limitValue);
            const start = this.offset + at;
            global.__hostCall(this.owner, "__putBytes", start, start + data.length, data);
        }
        get(...args) {
            const absolute = typeof args[0] === "number";
            const at = absolute ? args.shift() | 0 : this.positionValue;
            if (args.length === 0) {
                const value = this.read(at, 1)[0];
                if (!absolute) this.positionValue++;
                return value;
            }
            const [dst, off = 0, len = dst.length] = args;
            bufferRange(off, len, dst.length);
            const data = this.read(at, len);
            for (let i = 0; i < len; i++) dst[off + i] = data[i];
            if (!absolute) this.positionValue += len;
            return this;
        }
        put(...args) {
            const absolute = args.length > 1 && typeof args[0] === "number";
            const at = absolute ? args.shift() | 0 : this.positionValue;
            let data;
            if (typeof args[0] === "number") data = [args[0]];
            else if (args[0] instanceof PixmapBuffer) {
                const [src, off = src.position(), len = src.remaining()] = args;
                if (!absolute && src === this) throw new Error("Source is this buffer");
                data = src.read(off, len);
            } else {
                const [src, off = 0, len = src.length] = args;
                bufferRange(off, len, src.length);
                data = Array.from(src.slice(off, off + len));
            }
            this.write(at, data);
            if (!absolute) {
                this.positionValue += data.length;
                if (args[0] instanceof PixmapBuffer) args[0].positionValue += data.length;
            }
            return this;
        }
    }
    packagePath(["java", "nio"]).ByteBuffer = PixmapBuffer;
    for (const [suffix, type, count] of [
        ["Short", "Int16", 2], ["Char", "Uint16", 2], ["Int", "Int32", 4],
        ["Float", "Float32", 4], ["Double", "Float64", 8], ["Long", "BigInt64", 8]
    ]) {
        PixmapBuffer.prototype["get" + suffix] = function (index) {
            const at = index === undefined ? this.positionValue : index | 0;
            const bytes = new Uint8Array(this.read(at, count));
            const value = new DataView(bytes.buffer)["get" + type](0, this.orderValue === ByteOrder.LITTLE_ENDIAN);
            if (index === undefined) this.positionValue += count;
            return Number(value);
        };
        PixmapBuffer.prototype["put" + suffix] = function (...args) {
            const at = args.length === 1 ? this.positionValue : args[0] | 0;
            const bytes = new Uint8Array(count);
            const value = args[args.length - 1];
            new DataView(bytes.buffer)["set" + type](0, suffix === "Long" ? BigInt(value) : value,
                this.orderValue === ByteOrder.LITTLE_ENDIAN);
            this.write(at, Array.from(bytes));
            if (args.length === 1) this.positionValue += count;
            return this;
        };
    }
    const pixmapFormats = {};
    pixmapFormats.all = [
        ["alpha", 0x1401, 0x1906], ["intensity", 0x1401, 0x1906], ["luminanceAlpha", 0x1401, 0x190A],
        ["rgb565", 0x8363, 0x1907], ["rgba4444", 0x8033, 0x1908],
        ["rgb888", 0x1401, 0x1907], ["rgba8888", 0x1401, 0x1908]
    ].map(([name, glType, glFormat], index) => pixmapFormats[name] = Object.freeze({
        name: () => name, ordinal: () => index, toString: () => name, glType, glFormat
    }));
    pixmapFormats.values = () => pixmapFormats.all.slice();
    pixmapFormats.valueOf = name => {
        const value = pixmapFormats.all.find(format => format.name() === name);
        if (value === undefined) throw new Error("No such Pixmap.Format: " + name);
        return value;
    };
    Pixmap.Format = Object.freeze(pixmapFormats);
    const PixmapRegion = global.PixmapRegion = installClass("arc.graphics.g2d.PixmapRegion", class {
        constructor(...args) { this.set(...args); }
        set(pixmap, x = 0, y = 0, width = pixmap.width, height = pixmap.height) {
            this.pixmap = pixmap;
            this.x = x; this.y = y;
            this.width = width; this.height = height;
            return this;
        }
        get(x, y, color) {
            const value = this.pixmap.get(this.x + x, this.y + y);
            if (color !== undefined) color.set(value);
            return value;
        }
        getRaw(x, y) { return this.pixmap.getRaw(this.x + x, this.y + y); }
        getA(x, y) { return this.pixmap.getA(this.x + x, this.y + y); }
        crop(x = 0, y = 0, width = this.width, height = this.height) {
            return this.pixmap.crop(this.x + x, this.y + y, width, height);
        }
    }, false);
    const pixmapRegion = image => image instanceof PixmapRegion ? image : new PixmapRegion(image);

    // Source: Arc/arc-core/src/arc/Application.java
    const Application = packagePath(["arc"]).Application = {};
    const applicationTypeClass = "arc.Application.ApplicationType";
    const ApplicationType = Application.ApplicationType = {};
    descriptors.set(applicationTypeClass, Object.freeze({name: applicationTypeClass, adaptable: false}));
    const appTypes = ["android", "desktop", "headless", "web", "iOS"].map((name, ordinal) => {
        const type = Object.freeze({name: () => name, ordinal: () => ordinal, toString: () => name});
        objectClasses.set(type, applicationTypeClass);
        ApplicationType[name] = type;
        return type;
    });
    ApplicationType.values = () => appTypes.slice();
    ApplicationType.valueOf = name => {
        const type = appTypes.find(value => value.name() === name);
        if (type === undefined) throw new Error("No such ApplicationType: " + name);
        return type;
    };
    Object.freeze(ApplicationType);
    Object.freeze(Application);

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
    packagePath(["mindustry", "net"]).Packets = {
        AdminAction: Object.freeze(AdminAction),
        get KickReason() { return global.__hostRoot("KickReason"); }
    };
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
    // Source: Arc/arc-core/src/arc/util/Log.java and Strings.java
    const logLevels = [];
    const Log = global.Log = installClass("arc.util.Log", class {
        static get level() { return logLevels[global.__hostLog("level")]; }
        static set level(value) { global.__hostLog("level", value.ordinal()); }
        static get useColors() { return global.__hostLog("useColors"); }
        static set useColors(value) { global.__hostLog("useColors", value); }
        static log(level, text, ...args) {
            if (Log.level.ordinal() > level.ordinal()) return;
            const message = Log.format(text, ...args);
            if (typeof Log.logger === "function") Log.logger(level, message);
            else Log.logger.log(level, message);
        }
        static debug(text, ...args) { Log.log(Log.LogLevel.debug, text, ...args); }
        static info(text, ...args) { Log.log(Log.LogLevel.info, text, ...args); }
        static infoList(...args) {
            if (Log.level.ordinal() > Log.LogLevel.info.ordinal()) return;
            Log.info(args.map(value => String(value) + " ").join(""));
        }
        static infoTag(tag, text) { Log.info("[" + tag + "] " + text); }
        static warn(text, ...args) { Log.log(Log.LogLevel.warn, text, ...args); }
        static err(text, ...args) {
            if (args.length === 1 && args[0] instanceof Error) Log.log(Log.LogLevel.err, text + ": " + args[0]);
            else Log.log(Log.LogLevel.err, text, ...args);
        }
        static errTag(tag, text) { Log.err("[" + tag + "] " + text); }
        static format(text, ...args) { return Log.formatColors(text, Log.useColors, ...args); }
        static formatColors(text, useColors, ...args) {
            return typeof Log.formatter === "function"
                ? Log.formatter(String(text), useColors, args)
                : Log.formatter.format(String(text), useColors, ...args);
        }
        static removeColors(text) { return global.__hostLog("colors", String(text), false); }
        static addColors(text) { return global.__hostLog("colors", String(text), true); }
    }, false);
    const LogLevel = installClass("arc.util.Log.LogLevel", class {
        constructor(name, ordinal) { this.name = () => name; this.ordinal = () => ordinal; }
        toString() { return this.name(); }
        static values() { return logLevels.slice(); }
        static valueOf(name) {
            const level = logLevels.find(value => value.name() === name);
            if (level === undefined) throw new Error("No such LogLevel: " + name);
            return level;
        }
    }, false);
    for (const name of ["debug", "info", "warn", "err", "none"]) {
        LogLevel[name] = Object.freeze(new LogLevel(name, logLevels.length));
        logLevels.push(LogLevel[name]);
    }
    function logString(value, parents) {
        if (!Array.isArray(value) && !ArrayBuffer.isView(value)) return String(value);
        if (parents.includes(value)) return "[...]";
        parents.push(value);
        const text = "[" + Array.from(value, item => logString(item, parents)).join(", ") + "]";
        parents.pop();
        return text;
    }
    installClass("arc.util.Log.LogFormatter", class {
        constructor(callback) {
            if (callback !== undefined) this.format = typeof callback === "function" ? callback : callback.format;
        }
    }, true);
    installClass("arc.util.Log.LogHandler", class {
        constructor(callback) {
            if (callback !== undefined) this.log = typeof callback === "function" ? callback : callback.log;
        }
    }, true);
    installClass("arc.util.Log.DefaultLogFormatter", class {
        format(text, colors, ...args) {
            let index = 0;
            const message = text.replace(/@/g, () => index < args.length ? logString(args[index++], []) : "@");
            return colors ? Log.addColors(message) : Log.removeColors(message);
        }
    }, true);
    installClass("arc.util.Log.DefaultLogHandler", class {
        log(level, text) { global.__hostLog("default", level.ordinal(), String(text)); }
    }, true);
    installClass("arc.util.Log.NoopLogHandler", class {
        log(level, text) {}
    }, true);
    Log.formatter = new Log.DefaultLogFormatter();
    Log.logger = new Log.LogHandler((level, text) => global.__hostLog("write", level.ordinal(), String(text)));

    // Scripts.log has both (source, message) and (level, source, message)
    // overloads. Standalone realms expose the structured messages via take_logs.
    let arcLogger = false;
    global.__useArcLogger = () => { arcLogger = true; };
    global.log = function (...args) {
        const [level, source, value] = args.length === 2 ? [LogLevel.info, ...args] : args;
        if (arcLogger) Log.log(level, "[@]: @", String(source), String(value));
        else logs.push({level: level.name(), source: String(source), message: String(value)});
    };
    global.print = value => global.log(modName + "/" + scriptName, value);
    global.newFloats = capacity => new Float32Array(capacity);
    const scripts = Object.freeze({log: global.log, newFloats: global.newFloats, getClass: global.getRealClass});
    global.__scriptUtilities = scripts;

    // Native Rust handles are wrapped once per semantic identity.  The Rust
    // side receives only the hidden `NativeReceiver`; all field and method
    // access goes through the host provider for the current application scope.
    const contentMethods = new Set([
        "getContentType", "compareTo", "isVanilla", "isModded", "isPatchContent", "hasErrored",
        "getLogicId", "isBanned", "showUnlock", "isHidden", "logicVisible",
        "displayDescription", "isOnPlanet", "unlocked", "locked", "unlockedNow",
        "unlockedHost", "unlockedNowHost", "quietUnlock", "clearUnlock",
        "localized", "getEmoji", "isCompatible"
    ]);
    const contentAccessors = [
        ["block", "blocks", "block"], ["item", "items", "item"],
        ["liquid", "liquids", "liquid"], ["bullet", "bullets", "bullet"],
        ["statusEffect", "statusEffects", "status"], ["sector", "sectors", "sector"],
        ["unit", "units", "unit"], ["planet", "planets", "planet"],
        ["weather", "weathers", "weather"], ["unitStance", "unitStances", "unitStance"],
        ["unitCommand", "unitCommands", "unitCommand"]
    ];
    const staticEffectMethods = ["get", "shake", "floorDust", "floorDustAngle",
        "shockwaveDust", "decal", "scorch", "rubble"];
    const playlistAliases = new WeakMap();
    const randomSoundArrays = new WeakMap();
    const audioSourceMethods = [
        "stop", "getLength", "valid", "isLazy", "countPlaying", "dispose",
        "setPriority", "setMaxConcurrent", "setConcurrentGroup", "setSingleInstance",
        "setMinConcurrentInterrupt", "setMinConcurrentInterruptFraction"
    ];
    const textureArrayFields = new Set([
        "splashes", "teamRegions", "variantRegions", "variantShadowRegions", "wreckRegions",
        "segmentRegions", "segmentCellRegions", "segmentOutlineRegions", "treadRegions"
    ]);
    // A Java array has a fixed length and retains its identity after assignment
    // to another field. Keep a real JS Array (Boa's native argument converter
    // reads its slots), with setters forwarding only the changed element.
    const textureArrayLinks = Symbol("TextureRegion array links");
    const textureArrayViews = new Map();
    function sameTextureArray(a, b) {
        return a === b || (Array.isArray(a) && Array.isArray(b) && a.length === b.length &&
            a.every((value, i) => sameTextureArray(value, b[i])));
    }
    function textureArray(values, rows) {
        if (values === null || values[textureArrayLinks]) return values;
        const view = new Array(values.length);
        const links = new Map();
        Object.defineProperty(view, textureArrayLinks, {value: links});
        for (let i = 0; i < values.length; i++) {
            const publish = (...args) => {
                for (const write of links.values()) write(i, ...args);
            };
            const element = value => {
                if (!rows || value === null) return value;
                const row = textureArray(value, false);
                row[textureArrayLinks].set(publish, publish);
                return row;
            };
            let current = element(values[i]);
            Object.defineProperty(view, i, {
                enumerable: true, get: () => current,
                set(value) {
                    publish(value);
                    if (rows && current !== null) current[textureArrayLinks].delete(publish);
                    current = element(value);
                }
            });
        }
        Object.defineProperty(view, "length", {writable: false});
        return Object.preventExtensions(view);
    }
    function bindTextureArray(native, key, property, values, replacing) {
        const id = key + ":" + property;
        const old = textureArrayViews.get(id)?.deref();
        if (!replacing && sameTextureArray(old, values)) return old;
        if (old) old[textureArrayLinks].delete(id);
        if (values === null) {
            textureArrayViews.delete(id);
            return null;
        }
        const view = textureArray(values, property === "treadRegions");
        textureArrayViews.set(id, new WeakRef(view));
        view[textureArrayLinks].set(id, (...args) => {
            // A content reload can replace the original array outside JS.
            // In that case a retained reference now owns only its old slots.
            if (!sameTextureArray(view, global.__hostGet(native, property))) {
                view[textureArrayLinks].delete(id);
                textureArrayViews.delete(id);
                return;
            }
            global.__hostCall(native, "__setTextureRegionSlot", property, ...args);
        });
        return view;
    }
    const hostMethodsFor = (className, key) => {
        if (key === "audio:Audio") return new Set([
            "initialized", "isPlaying", "protect", "play", "stop", "setPaused", "setLooping",
            "setPitch", "setVolume", "set", "countPlaying", "countTotalPlaying", "newSound", "newMusic", "dispose"
        ]);
        if (key === "audio:Sounds") return new Set([
            "getSoundId", "getSound", "registerSound", "unregisterSound"
        ]);
        if (key === "audio:tree") return new Set(["loadSound", "loadMusic", "getAudioPath", "get", "resolve"]);
        if (key.startsWith("audio:file:")) return new Set([
            "name", "nameWithoutExtension", "path", "pathWithoutExtension", "extension", "exists", "length", "readBytes"
        ]);
        if (className === "mindustry.audio.MusicContainer") return new Set(["get"]);
        if (className === "mindustry.audio.SoundLoop") return new Set(["update", "stop"]);
        if (key === "audio:SoundControl") return new Set(["findMusic"]);
        if (key === "audio:control") return new Set([
            "stop", "keepSilent", "isPlaying", "getCurrent", "findMusic", "playMusic", "playRandom", "loop"
        ]);
        if (className === "arc.audio.AudioBus") return new Set([
            ...audioSourceMethods, "play", "playing", "setVolume"
        ]);
        if (className === "arc.audio.Music") return new Set([
            ...audioSourceMethods, "load", "play", "pause", "isPlaying", "isLooping", "setLooping",
            "setVolume", "getVolume", "set", "getPosition", "setPosition"
        ]);
        if (className === "arc.audio.Sound" || className === "arc.audio.RandomSound") return new Set([
            ...audioSourceMethods, "load", "loadLazy", "checkLazyLoad", "play", "at", "loop",
            "setBus", "calcPan", "calcVolume", "calcFalloff", "setMinInterval", "setFalloffOffset"
        ]);
        if (key.startsWith("audio:playlist:")) return new Set([
            "get", "first", "peek", "pop", "isEmpty", "any", "toArray", "set", "add",
            "addAll", "addUnique", "remove", "clear", "insert", "swap", "removeRange",
            "reverse", "shuffle", "random", "truncate"
        ]);
        if (className === "mindustry.entities.Effect") return key === "fx:Effect"
            ? new Set(["new", ...staticEffectMethods])
            : new Set(["at", "create", "init", "shouldCreate", "wrap"]);
        if (className === "mindustry.ui.fragments.ConsoleFragment") return new Set([
            "open", "shown", "clearMessages", "injectConsoleVariables", "toggleMobile",
            "close", "toggle", "hide", "updateChat", "clearChatInput"
        ]);
        if (className === "mindustry.core.UI") return new Set([
            "getIcon",
            "showInfo", "showStartupInfo", "showInfoText", "showSmall", "showText", "showErrorMessage",
            "showInfoFade", "showInfoToast", "showInfoPopup", "announce", "hasAnnouncement"
        ]);
        if (key === "singleton:EntityGroup") return new Set(["nextId", "checkNextId"]);
        if (className === "mindustry.world.Tile") return new Set([
            "block", "cblock", "floor", "overlay", "team", "pos", "array",
            "worldx", "worldy", "drawx", "drawy", "isCenter"
        ]);
        if (key.startsWith("group:")) return new Set([
            "size", "isEmpty", "first", "index", "rawSeq", "useTree", "mappingEnabled", "getByID"
        ]);
        if (key.startsWith("entity:") || key.startsWith("updater:")) return new Set(["isAdded"]);
        if (key.startsWith("graph:")) return new Set([
            "getID", "getLastScaledPowerIn", "getLastScaledPowerOut", "getLastCapacity",
            "getPowerBalance", "hasPowerBalanceSamples", "getLastPowerNeeded", "getLastPowerProduced",
            "getLastPowerStored", "getSatisfaction"
        ]);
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
        if (key.startsWith("cache-layer:shader:")) return new Set([
            "bind", "apply", "textureName", "hasUniform", "setUniformi", "setUniformf",
            "getUniformLocation", "fetchUniformLocation", "isCompiled", "getLog",
            "getVertexShaderSource", "getFragmentShaderSource", "dispose", "isDisposed"
        ]);
        if (className === "arc.graphics.Cubemap") return key === "graphics:Cubemap"
            ? new Set(["new"]) : new Set(["getDepth", "getTextureObjectHandle", "bind", "dispose"]);
        if (className === "mindustry.graphics.CubemapMesh") return new Set(["setCubemap"]);
        if (className === "arc.graphics.g2d.TextureRegion") return new Set(["scl", "found"]);
        if (className === "arc.graphics.g2d.TextureAtlas") return new Set(["find", "has", "white", "isFound", "getPixmap"]);
        if (className === "mindustry.graphics.MultiPacker") return new Set([
            "registerOutlined", "isOutlined", "has", "get", "getPacked", "add", "printStats"
        ]);
        if (className === "arc.graphics.Pixmap") return key === "atlas:Pixmap" ? new Set(["new"]) : new Set([
            "get", "getClamp", "getRaw", "getA", "empty", "in", "getWidth", "getHeight",
            "set", "setRaw", "copy", "crop", "flipX", "flipY", "outline", "fill", "draw",
            "drawLine", "drawRect", "fillRect", "drawCircle", "fillCircle",
            "getGLFormat", "getGLInternalFormat", "getGLType", "dispose", "isDisposed", "each", "replace"
        ]);
        if (className === "arc.Graphics") return new Set(["getWidth", "getHeight"]);
        if (className === "arc.mock.MockGraphics") return new Set([
            "getFrameId", "getDeltaTime", "getFramesPerSecond", "incrementFrameId", "updateTime",
            "getWidth", "getHeight", "getBackBufferWidth", "getBackBufferHeight", "getPpiX",
            "getPpiY", "getPpcX", "getPpcY", "getDensity", "getAspect", "getSafeInsets",
            "getGL20", "getGL30", "getBufferFormat", "isHidden", "isPortrait", "isGL30Available",
            "supportsInstancing", "isContinuousRendering", "isFullscreen", "supportsExtension",
            "setFullscreen", "setGL20", "setGL30", "setTitle", "setVSync", "setContinuousRendering",
            "setPreferredFPS", "setWindowPosition", "setWindowSize", "requestRendering"
        ]);
        if (className === "mindustry.core.Renderer") return new Set(["getDisplayScale"]);
        if (key.startsWith("content:")) return contentMethods;
        if (className === "arc.Input") return new Set([
            "mouseWorldX", "mouseWorldY", "mouseX", "mouseY", "shift", "alt", "ctrl"
        ]);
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
            "remove", "toggle", "getBool", "getInt", "getLong", "getFloat", "getString",
            "getBytes", "keys", "keySize"
        ]);
        if (className === "arc.util.I18NBundle") return new Set([
            "get", "has", "getOrNull", "getNotNull", "format", "formatString", "formatFloat"
        ]);
        if (className === "mindustry.core.World") return new Set([
            "width", "height", "unitWidth", "unitHeight", "isInvalidMap", "isGenerating",
            "setGenerating", "conv", "unconv", "toTile", "tile", "tileBuilding", "rawTile",
            "tileWorld", "build", "buildWorld", "floor", "floorWorld", "solid", "passable",
            "wallSolid", "wallSolidFull", "isAccessible", "isInMapArea", "packArray",
            "getDarkness", "getWallDarkness"
        ]);
        if (className === "mindustry.core.ContentLoader") return new Set([
            "getByName", "getByID", "byName", "getLastAdded", "getBy", "getNamesBy"
        ]);
        if (key.startsWith("content-names:")) return new Set(["get", "containsKey", "isEmpty", "notEmpty"]);
        if (className === "mindustry.gen.Player") return new Set([
            "unit", "team", "core", "isLocal", "plainName", "coloredName", "sendMessage",
            "sendUnformatted", "kick", "uuid", "usid", "ip", "isAdded", "isRemote",
            "isBuilder", "isPinging", "dead", "displayAmmo", "clipSize", "bestCore", "closestCore",
            "isValidController", "isLogicControllable"
        ]);
        if (className === "mindustry.gen.Bullet") return new Set(["isAdded", "rotation"]);
        if (className === "mindustry.type.ItemStack" && !key.startsWith("itemstack:"))
            return new Set(["copy"]);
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
        if (className === "mindustry.core.NetServer") return new Set([
            "votesRequired", "isWaitingForPlayers", "fixName", "checkColor", "kickAll",
            "assignTeam", "buildHealthUpdate", "writeBlockSnapshots", "sendTexture", "removeTexture"
        ]);
        if (className === "mindustry.net.NetConnection") return new Set([
            "isConnected", "kick", "close", "blacklist"
        ]);
        if (className === "mindustry.net.Packets.KickReason") return key === "singleton:KickReason"
            ? new Set(["values", "valueOf"]) : new Set(["name", "ordinal", "extraText"]);
        if (className === "mindustry.net.Packets.ConnectPacket") return new Set(["getPriority"]);
        if (className === "mindustry.mod.DataManager") return new Set([
            "getAssets", "getPatches", "getContent", "getBundles", "getImages", "getMusic",
            "getSounds", "hasExternalAssets"
        ]);
        if (key.startsWith("dataasset:")) return new Set([
            "setPath", "getType", "getData", "getFullPath", "isAlwaysEmbedded"
        ]);
        if (key === "singleton:DataAssetType") return new Set(["values", "valueOf"]);
        if (key.startsWith("dataassettype:")) return new Set(["name", "ordinal", "create", "localized"]);
        if (key.startsWith("connectmods:") || key.startsWith("save-assets:")) return new Set([
            "get", "first", "peek", "pop", "isEmpty", "any", "toArray", "set", "add", "addAll", "remove", "clear"
        ]);
        if (className === "arc.struct.Seq") return new Set([
            "get", "first", "peek", "isEmpty", "any", "toArray"
        ]);
        if (className === "mindustry.game.Team") return new Set([
            "get", "values", "items", "data", "cores", "rules", "core", "active", "isAlive", "isAI", "isOnlyAI",
            "needsFlowField", "activateUnitFactories", "localized", "coloredName", "compareTo",
            "sense", "senseObject"
        ]);
        if (className === "mindustry.game.Teams") return new Set([
            "get", "getOrNull", "getActive", "playerCores", "cores", "isActive", "canInteract",
            "closestCore", "closestEnemyCore", "anyEnemyCoresWithin", "anyEnemyCoresWithinBuildRadius",
            "updateActive", "registerCore", "unregisterCore", "updateTeamStats"
        ]);
        if (className === "mindustry.game.Teams.TeamData") return new Set([
            "unitCache", "getUnits", "getBuildings", "getCount", "countType", "updateCount",
            "active", "hasCore", "isAlive", "noCores", "core", "hasAI", "getClustered"
        ]);
        if (className === "mindustry.game.Rules.TeamRules") return new Set(["get"]);
        if (className === "mindustry.core.GameState") return new Set([
            "boss", "hasSpawns", "isCampaign", "hasSector", "getSector", "getPlanet", "isEditor",
            "isPaused", "isPlaying", "isGame", "isMenu", "is", "getState"
        ]);
        if (className === "mindustry.core.GameState.State") return key === "singleton:GameState.State"
            ? new Set(["values", "valueOf"]) : new Set(["name", "ordinal"]);
        if (className === "arc.struct.Queue" && key.startsWith("teams:")) return new Set([
            "get", "first", "last", "isEmpty", "add", "addFirst", "addLast", "removeFirst",
            "removeLast", "removeIndex", "clear", "ensureCapacity", "shrink"
        ]);
        if (className === "arc.struct.ObjectMap" && key.startsWith("teams:")) return new Set([
            "get", "containsKey", "isEmpty"
        ]);
        if (className === "mindustry.game.Rules") return new Set([
            "mode", "hasEnv", "buildRadius", "unitBuildSpeed", "unitCost", "unitDamage", "unitHealth",
            "unitCrashDamage", "unitMineSpeed", "blockHealth", "blockDamage", "buildSpeed", "isBanned",
            "unitActivationDelay", "isInfiniteResources"
        ]);
        if (className === "mindustry.world.modules.ItemModule" && key !== "singleton:ItemModule") return new Set([
            "copy", "length", "total", "any", "empty", "first", "take", "get", "has",
            "set", "add", "remove", "clear", "getFlowRate", "hasFlowItem", "stopFlow",
            "handleFlow", "undoFlow"
        ]);
        if (className === "mindustry.ctype.ContentType") return key === "singleton:ContentType"
            ? new Set(["values", "valueOf"]) : new Set(["name", "ordinal"]);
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
    // Rhino exposes Java byte[] as a fixed-length, signed, mutable array.
    // A view can outlive packet delivery; it never caches a second byte store.
    const packetArrays = new WeakSet();
    function packetArray(native, offset, length) {
        const index = property => typeof property === "string" && /^(0|[1-9]\d*)$/.test(property);
        const bound = n => n < 0 ? Math.max(0, length + n) : Math.min(length, n);
        const target = Object.create(Int8Array.prototype);
        Object.defineProperties(target, {
            length: {value: length}, byteLength: {value: length}, byteOffset: {value: offset},
            [Symbol.toStringTag]: {value: "byte[]"},
            [Symbol.iterator]: {value: Array.prototype.values},
            subarray: {value(start = 0, end = length) {
                const from = bound(start | 0);
                return packetArray(native, offset + from, Math.max(0, bound(end | 0) - from));
            }},
            set: {value(items, start = 0) {
                const source = Int8Array.from(items);
                if (start < 0 || start + source.length > length) throw new RangeError("byte[] index out of bounds");
                for (let i = 0; i < source.length; i++) this[start + i] = source[i];
            }}
        });
        return new Proxy(target, {
            get(object, property, receiver) {
                if (index(property)) {
                    if (+property >= length) return undefined;
                    return global.__hostGet(native, String(offset + +property));
                }
                if (Object.prototype.hasOwnProperty.call(object, property)) return Reflect.get(object, property, receiver);
                if (["fill", "reverse", "copyWithin", "entries", "keys", "values"].includes(property))
                    return Array.prototype[property];
                if (property === "sort") return function (compare) {
                    this.set(Int8Array.from(this).sort(compare));
                    return this;
                };
                if (property === "buffer") return Int8Array.from(receiver).buffer;
                if (typeof property === "string" && property !== "constructor" && typeof Int8Array.prototype[property] === "function")
                    return (...args) => Int8Array.from(receiver)[property](...args);
                return Reflect.get(object, property, receiver);
            },
            has(object, property) {
                return index(property) ? +property < length : Reflect.has(object, property);
            },
            set(object, property, value) {
                if (!index(property) || +property >= length) throw new RangeError("byte[] index out of bounds");
                global.__hostSet(native, String(offset + +property), Number(value) << 24 >> 24);
                return true;
            }
        });
    }
    global.__wrapNativeReceiver = function (native, key, className) {
        if (className === adminActionClass) {
            const value = AdminAction.all[Number(key.slice("admin-action:".length))];
            nativeObjects.set(value, native);
            return value;
        }
        const previous = nativeCache.get(String(key));
        if (previous !== undefined) {
            const existing = previous.deref();
            if (existing !== undefined) return playlistAliases.get(existing)?.deref() ?? existing;
        }
        if (className === "byte[]") {
            const bytes = packetArray(native, 0, global.__hostGet(native, "length"));
            packetArrays.add(bytes);
            nativeObjects.set(bytes, native);
            objectClasses.set(bytes, className);
            nativeCache.set(String(key), new WeakRef(bytes));
            return bytes;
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
            value: key.startsWith("content:") || key.startsWith("content-type:") || key.startsWith("team:")
                    || key.startsWith("items:") || key.startsWith("logic:access:") || key.startsWith("dataassettype:")
                    || key.startsWith("menu-result:") || key.startsWith("menu-values:")
                    || key.startsWith("gamemode:") || key.startsWith("game-state:") || key.startsWith("stack:")
                    || key.startsWith("kick-reason:")
                    || key.startsWith("audio:sound:") || key.startsWith("audio:music:")
                    || key.startsWith("audio:file:") || key.startsWith("audio:container:")
                ? (...args) => global.__hostCall(native, "toString", ...args)
                : () => String(className) + "{" + String(key) + "}"
        });
        const proxy = new Proxy(target, {
            get(object, property, receiver) {
                if (Reflect.has(object, property)) return Reflect.get(object, property, receiver);
                if (typeof property === "symbol") return Reflect.get(object, property, receiver);
                if (key.startsWith("content:") && textureArrayFields.has(property)) {
                    return bindTextureArray(native, key, property, global.__hostGet(native, property), false);
                }
                if (nativeClass === "arc.audio.RandomSound" && property === "sounds") {
                    if (randomSoundArrays.has(receiver)) return randomSoundArrays.get(receiver);
                    const sounds = global.__hostGet(native, property);
                    const array = new Proxy(sounds, {
                        set(items, index, value) {
                            if (!Number.isInteger(Number(index)) || index < 0 || index >= items.length)
                                throw new RangeError("Sound[] index out of range: " + String(index));
                            if (randomSoundArrays.get(receiver) === array) {
                                const values = items.slice();
                                values[index] = value;
                                global.__hostSet(native, property, values);
                            }
                            return Reflect.set(items, index, value);
                        }
                    });
                    randomSoundArrays.set(receiver, array);
                    return array;
                }
                // Rhino exposes both a field and a fluent setter under the same name.
                if (key.startsWith("fx:definition:") &&
                        ["startDelay", "baseRotation", "followParent", "rotWithParent", "layer"].includes(property)) {
                    const setter = (...args) => global.__hostCall(native, property, ...args);
                    setter[Symbol.toPrimitive] = setter.valueOf = () => global.__hostGet(native, property);
                    return setter;
                }
                if (methods.has(String(property))) {
                    if (nativeClass === "arc.util.I18NBundle") {
                        // Preserve numeric arguments for the receiving bundle's NumberFormat.
                        const argument = value => value === null || typeof value === "number"
                            ? value : String(value);
                        return (...args) => {
                            if (args.length && args[0] !== null) args[0] = String(args[0]);
                            if (property === "get" && args.length === 2 && args[1] !== null)
                                args[1] = String(args[1]);
                            if (property === "format" || property === "formatString") {
                                if (args.length === 2 && Array.isArray(args[1]))
                                    args[1] = Array.from(args[1], argument);
                                else for (let i = 1; i < args.length; i++) args[i] = argument(args[i]);
                            }
                            if (property === "formatFloat") {
                                for (let i = 1; i < args.length; i++)
                                    if (typeof args[i] === "string") args[i] = Number(args[i]);
                            }
                            return global.__hostCall(native, property, ...args);
                        };
                    }
                    if (nativeClass === "mindustry.core.UI" && property === "getIcon") return uiIcon;
                    if (nativeClass === "mindustry.core.UI") {
                        const strings = ["showInfoText", "showSmall", "showText", "showInfoPopup"].includes(property)
                            ? 2 : property === "hasAnnouncement" ? 0 : 1;
                        return (...args) => {
                            // Rhino coerces String arguments before entering UI.java. Keep null
                            // distinct from the literal "null", particularly for popup removal.
                            for (let i = 0; i < args.length; i++) {
                                if (i < strings) {
                                    if (args[i] !== null) args[i] = String(args[i]);
                                } else if (typeof args[i] === "string") args[i] = Number(args[i]);
                            }
                            return global.__hostCall(native, property, ...args);
                        };
                    }
                    if ((key === "atlas:packer" && ["get", "getPacked"].includes(property)) ||
                            (key === "graphics:Atlas" && property === "getPixmap")) {
                        return region => {
                            const view = global.__hostCall(native, property,
                                typeof region === "string" ? region : region.name);
                            return view === null ? null : new PixmapRegion(...view);
                        };
                    }
                    if (key === "atlas:packer" && property === "has") {
                        return (page, name) => name === undefined ? global.__hostCall(native, property, page)
                            : global.__hostCall(native, property, page.ordinal(), name);
                    }
                    if (key === "atlas:packer" && property === "add") {
                        return (page, name, image, splits = null, pads = null) => {
                            const view = pixmapRegion(image);
                            global.__hostCall(native, property, page.ordinal(), name, view.pixmap,
                                view.x, view.y, view.width, view.height, splits === null ? null : Array.from(splits),
                                pads === null ? null : Array.from(pads));
                        };
                    }
                    if (nativeClass === "arc.graphics.Pixmap" && ["each", "replace"].includes(property)) {
                        return callback => {
                            const {width, height} = receiver;
                            for (let y = 0; y < height; y++) {
                                for (let x = 0; x < width; x++) {
                                    if (property === "each") consume(callback, x, y);
                                    else receiver.setRaw(x, y, consume(callback, receiver.getRaw(x, y)));
                                }
                            }
                        };
                    }
                    if (nativeClass === "arc.graphics.Pixmap" && property === "draw") {
                        return (image, ...args) => {
                            const view = pixmapRegion(image);
                            let sx = 0, sy = 0, sw = view.width, sh = view.height;
                            let dx = 0, dy = 0, dw = sw, dh = sh, filter = false, blend = false;
                            switch (args.length) {
                                case 0: break;
                                case 1: [blend] = args; break;
                                case 2: case 3: [dx, dy, blend = false] = args; break;
                                case 4: case 5: [dx, dy, dw, dh, filter = false] = args; break;
                                case 6:
                                    [dx, dy, sx, sy, sw, sh] = args;
                                    dw = sw; dh = sh;
                                    break;
                                case 8: case 9: case 10:
                                    [sx, sy, sw, sh, dx, dy, dw, dh, filter = false, blend = false] = args;
                                    break;
                                default: throw new TypeError("Invalid Pixmap.draw arguments");
                            }
                            global.__hostCall(native, property, view.pixmap, sx + view.x, sy + view.y,
                                sw, sh, dx, dy, dw, dh, filter, blend);
                        };
                    }
                    if (key.startsWith("audio:playlist:") && ["set", "add", "addAll"].includes(property)) {
                        return (...args) => {
                            if (args[0] instanceof Seq || args[0]?.[Symbol.toStringTag] === "arc.struct.Seq")
                                args[0] = Array.from(args[0]);
                            return global.__hostCall(native, property, ...args);
                        };
                    }
                    if (key.startsWith("audio:file:") && property === "readBytes") {
                        return () => Int8Array.from(global.__hostCall(native, property));
                    }
                    if ((key.startsWith("audio:sound:") || key.startsWith("audio:music:")) && property === "load") {
                        return (data, ...args) => global.__hostCall(native, property,
                            ArrayBuffer.isView(data) ? Array.from(data) : data, ...args);
                    }
                    if (key.startsWith("audio:sound:") && property === "checkLazyLoad") {
                        return complete => {
                            const id = global.__registerHostCallback(complete, "run");
                            if (!global.__hostCall(native, property, id)) global.__releaseHostCallback(id);
                        };
                    }
                    if ((key.startsWith("audio:sound:") && property === "at") ||
                            (key === "audio:control" && property === "loop")) {
                        return (...args) => global.__hostCall(native, property, ...args.map(arg =>
                            arg instanceof Vec2 && !nativeObjects.has(arg) ? [arg.x, arg.y] : arg));
                    }
                    if (nativeClass === "mindustry.entities.Effect" &&
                            ["at", "create", "shake"].includes(property)) {
                        const convert = arg => {
                            if (arg instanceof Vec2 && !nativeObjects.has(arg)) return [arg.x, arg.y];
                            if (arg instanceof Seq) return arg.toArray().map(convert);
                            return Array.isArray(arg) ? arg.map(convert) : arg;
                        };
                        return (...args) => {
                            if (property !== "shake" && (args.length >= 4 || args[1] === true)
                                    && global.__hostGet(native, "__script")) {
                                if (args.length === 2 && args[0] instanceof Vec2 && !nativeObjects.has(args[0])) {
                                    args = [args[0].x, args[0].y, 0, args[0]];
                                }
                                // Keep the original JS object (including cyclic data and
                                // closures) in its own realm until the effect is freed.
                                const data = args[args.length - 1];
                                if (data !== null && !nativeObjects.has(data) &&
                                        (typeof data === "object" || typeof data === "function")) {
                                    args[args.length - 1] = () => data;
                                }
                            }
                            return global.__hostCall(native, property, ...args.map(convert));
                        };
                    }
                    if ((key.startsWith("connectmods:") || key.startsWith("save-assets:")) &&
                            ["set", "add", "addAll"].includes(property)) {
                        return (...args) => {
                            if (args.length === 1 && args[0]?.[Symbol.toStringTag] === "arc.struct.Seq")
                                args[0] = Array.from(args[0]);
                            if (args.length === 1 && args[0] instanceof Seq)
                                args[0] = args[0].toArray();
                            return global.__hostCall(native, property, ...args);
                        };
                    }
                    if (className === "mindustry.gen.Call" && property.startsWith("clientLogicData")) {
                        return (channel, value) => global.__hostCall(native, property, channel, encodeLogicData(value));
                    }
                    if (className === "mindustry.core.NetServer" && property === "assignTeam") {
                        return (...args) => {
                            if (args.length === 2) args[1] = Array.from(args[1]);
                            return global.__hostCall(native, property, ...args);
                        };
                    }
                    if ((className === "mindustry.gen.Call" && property.includes("BinaryPacket")) ||
                            (className === "mindustry.core.NetServer" && property === "sendTexture")) {
                        return (...args) => {
                            const last = args.length - 1;
                            if (className !== "mindustry.gen.Call" || !packetArrays.has(args[last]))
                                args[last] = Array.from(args[last]);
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
                if (className === "mindustry.net.Packets.ConnectPacket" && property === "mods") {
                    value = Array.from(value);
                }
                if (key.startsWith("content:") && textureArrayFields.has(property)) {
                    global.__hostSet(native, property, value);
                    bindTextureArray(native, key, property, value, true);
                    return true;
                }
                if (nativeClass === "arc.audio.RandomSound" && property === "sounds") {
                    global.__hostSet(native, property, Array.from(value));
                    randomSoundArrays.delete(receiver);
                    return true;
                }
                if (key === "audio:control" && value instanceof Seq && !nativeObjects.has(value)
                        && ["ambientMusic", "bossMusic", "darkMusic"].includes(property)) {
                    // A Seq.with(...) assigned by a script keeps its identity. All aliases
                    // must write through to the same playlist selected by SoundControl.
                    global.__hostSet(native, property, value.toArray());
                    const playlist = global.__hostGet(native, property);
                    nativeObjects.set(value, nativeObjects.get(playlist));
                    playlistAliases.set(playlist, new WeakRef(value));
                    Object.defineProperties(value, {
                        size: {get: () => playlist.size},
                        items: {get: () => playlist.toArray()}
                    });
                    for (const method of hostMethodsFor("arc.struct.Seq", "audio:playlist:"))
                        Object.defineProperty(value, method, {value: (...args) => playlist[method](...args)});
                    return true;
                }
                global.__hostSet(native, String(property), value);
                return true;
            }
        });
        if (key.startsWith("audio:container:") || key.startsWith("audio:loop:") ||
                key.startsWith("audio:sound:") || key.startsWith("audio:music:") || key.startsWith("audio:bus:")) {
            Object.setPrototypeOf(target, classes.get(nativeClass).prototype);
        }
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
        if (className === "arc.Application") {
            const getType = () => appTypes[global.__hostCall(native, "getType")];
            Object.defineProperties(target, {
                getType: {value: getType},
                isDesktop: {value: () => getType() === ApplicationType.desktop},
                isHeadless: {value: () => getType() === ApplicationType.headless},
                isAndroid: {value: () => getType() === ApplicationType.android},
                isIOS: {value: () => getType() === ApplicationType.iOS},
                isWeb: {value: () => getType() === ApplicationType.web},
                isMobile: {value() {
                    const type = getType();
                    return type === ApplicationType.android || type === ApplicationType.iOS;
                }}
            });
            Object.defineProperty(target, "post", {value(runnable) {
                const id = global.__registerHostCallback(runnable, "run");
                try { global.__hostCall(native, "post", id); }
                catch (error) { global.__releaseHostCallback(id); throw error; }
            }});
        }
        if (className === "mindustry.core.World") {
            Object.defineProperty(target, "buildWorld", {value(x, y) {
                if (arguments.length === 1) {
                    const pos = x;
                    if (pos[Symbol.toStringTag] === "mindustry.world.Tile")
                        return global.__hostCall(native, "buildWorld", pos);
                    x = nativeObjects.has(pos) || typeof pos.getX !== "function" ? pos.x : pos.getX();
                    y = nativeObjects.has(pos) || typeof pos.getY !== "function" ? pos.y : pos.getY();
                }
                return global.__hostCall(native, "buildWorld", x, y);
            }});
            Object.defineProperty(target, "getQuadBounds", {value(rect) {
                return rect.set(...global.__hostCall(native, "getQuadBounds"));
            }});
            for (const name of ["raycast", "raycastEach", "raycastEachWorld",
                "raycastEachNoDiagonal", "raycastEachNoDiagonalWorld"]) {
                Object.defineProperty(target, name, {value(x1, y1, x2, y2, cons) {
                    const points = global.__hostCall(native, name, x1, y1, x2, y2);
                    for (let i = 0; i < points.length; i += 2) {
                        const hit = typeof cons === "function" ? cons(points[i], points[i + 1])
                            : cons.accept(points[i], points[i + 1]);
                        if (hit) return name === "raycast" ? true : undefined;
                    }
                    if (name === "raycast") return false;
                }});
            }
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
        if (key.startsWith("cache-layer:object:") || key.startsWith("cache-layer:shader:")) {
            Object.setPrototypeOf(target, classes.get(nativeClass).prototype);
            if (key.startsWith("cache-layer:shader:")) {
                Object.defineProperty(target, "setUniformf", {value(name, ...values) {
                    if (values.length === 1 && typeof values[0] === "object") {
                        const value = values[0];
                        if (value instanceof global.Color) values = [value.r, value.g, value.b, value.a];
                        else values = "z" in value ? [value.x, value.y, value.z] : [value.x, value.y];
                    }
                    return global.__hostCall(native, "setUniformf", name, ...values);
                }});
            }
        }
        if (key.startsWith("graphics:cubemap:")) {
            const {TextureFilter, TextureWrap} = packages.arc.graphics.Texture;
            const lookup = (type, method) => {
                const glEnum = global.__hostCall(native, method);
                return type.all.find(entry => entry.glEnum === glEnum);
            };
            Object.setPrototypeOf(target, global.Cubemap.prototype);
            Object.defineProperties(target, {
                setFilter: {value: (min, mag = min) => global.__hostCall(native, "setFilter", min.glEnum, mag.glEnum)},
                getMinFilter: {value: () => lookup(TextureFilter, "getMinFilter")},
                getMagFilter: {value: () => lookup(TextureFilter, "getMagFilter")},
                setWrap: {value: (u, v = u) => global.__hostCall(native, "setWrap", u.getGLEnum(), v.getGLEnum())},
                getUWrap: {value: () => lookup(TextureWrap, "getUWrap")},
                getVWrap: {value: () => lookup(TextureWrap, "getVWrap")}
            });
        }
        if (className === "arc.Input") {
            for (const method of ["keyDown", "keyTap", "keyRelease", "axis", "axisTap"]) {
                Object.defineProperty(target, method, {value: key => key instanceof KeyBind
                    ? global.__hostCall(native, method, key._id, true)
                    : global.__hostCall(native, method, key.ordinal())});
            }
            const mouse = new Vec2();
            Object.defineProperties(target, {
                mouse: {value: () => mouse.set(proxy.mouseX(), proxy.mouseY())},
                mouseWorld: {value: (x, y) => {
                    if (x === undefined) return mouse.set(proxy.mouseWorldX(), proxy.mouseWorldY());
                    const {camera, graphics} = global.Core;
                    return mouse.set((x / graphics.getWidth() - 0.5) * camera.width + camera.position.x,
                        (y / graphics.getHeight() - 0.5) * camera.height + camera.position.y);
                }},
                mouseScreen: {value: (x, y) => {
                    const {camera, graphics} = global.Core;
                    return mouse.set(((x - camera.position.x) / camera.width + 0.5) * graphics.getWidth(),
                        ((y - camera.position.y) / camera.height + 0.5) * graphics.getHeight());
                }},
                getKeyName: {value: key => key.getName()}
            });
        }
        if (className === "arc.graphics.Camera") {
            const position = new Vec2();
            Object.defineProperty(target, "position", {get() {
                return position.set(global.__hostGet(native, "x"), global.__hostGet(native, "y"));
            }});
        }
        if (key.startsWith("graphics:color:") || (key.startsWith("member:") &&
                (className === "arc.graphics.Color" || className === "mindustry.type.ItemStack"))) {
            Object.defineProperty(target, "toString", {value: () => global.__hostCall(native, "toString")});
        }
        if (className === "mindustry.ui.fragments.ConsoleFragment") {
            Object.defineProperty(target, "addMessage", {
                value: message => global.__hostCall(native, "addMessage", String(message))
            });
        }
        if (className === "mindustry.ui.dialogs.SettingsMenuDialog") {
            if (settingsMenu === undefined) settingsMenu = makeSettingsMenu(native);
            Object.setPrototypeOf(target, SettingsMenuDialog.prototype);
            Object.assign(target, settingsMenu);
        }
        if (className === "arc.Settings") {
            for (const method of ["put", "defaults", "getBytes"]) {
                Object.defineProperty(target, method, {value: (...args) =>
                    global.__hostCall(native, method, ...args.map(arg => ArrayBuffer.isView(arg) ? Array.from(arg) : arg))
                });
            }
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
                if (type == null) throw new TypeError("Packet type is required");
                type = String(type);
                if (!map.has(type)) map.set(type, packetHandlers(native, binary, type));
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
        if (key.startsWith("menu-values:") || key.startsWith("content-names:")) {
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
        if (key.startsWith("dataassettype:")) {
            Object.defineProperties(target, {
                extensions: {value: new Seq(global.__hostGet(native, "extensions"))},
                constructor: {value: {get: () => proxy.create()}}
            });
        }
        if (className === "arc.struct.Seq") {
            // EntityGroup.rawSeq() uses local loop indices, unlike EntityGroup.each.
            const groupSeq = key.startsWith("group-seq:") && !key.startsWith("group-seq:graph:");
            Object.defineProperties(target, {
                [Symbol.iterator]: {value: function* () {
                    for (let i = 0; i < proxy.size; i++) yield proxy.get(i);
                }},
                each: {value(first, second) {
                    for (let i = 0; i < proxy.size; i++) {
                        const value = proxy.get(i);
                        if (second === undefined) consume(first, value);
                        else if (consume(first, value)) {
                            consume(second, groupSeq ? global.__hostCall(native, "__slot", i) : value);
                        }
                    }
                }},
                find: {value(predicate) {
                    for (let i = 0; i < proxy.size; i++) {
                        const value = proxy.get(i);
                        if (consume(predicate, value)) {
                            return groupSeq ? global.__hostCall(native, "__slot", i) : value;
                        }
                    }
                    return null;
                }},
                firstOpt: {value: () => proxy.isEmpty() ? null : proxy.first()},
                copy: {value: () => new Seq(proxy.toArray())},
                indexOf: {value(item) {
                    for (let i = 0; i < proxy.size; i++) if (proxy.get(i) === item) return i;
                    return -1;
                }},
                contains: {value(item) {
                    if (typeof item === "function" || objectClasses.get(item) === "arc.func.Boolf") {
                        for (const value of proxy) if (consume(item, value)) return true;
                        return false;
                    }
                    return proxy.indexOf(item) !== -1;
                }},
                count: {value(predicate) {
                    let count = 0;
                    for (const value of proxy) if (consume(predicate, value)) count++;
                    return count;
                }},
                select: {value(predicate) {
                    const result = new Seq();
                    for (const value of proxy) if (consume(predicate, value)) result.add(value);
                    return result;
                }},
                map: {value(mapper) {
                    const result = new Seq();
                    for (const value of proxy) result.add(consume(mapper, value));
                    return result;
                }},
                toString: {value: (separator) => separator === undefined
                    ? "[" + Array.from(proxy, String).join(", ") + "]"
                    : Array.from(proxy, String).join(separator)}
            });
        }
        if (key.startsWith("teams:") && className.endsWith("[]")) {
            Object.defineProperty(target, Symbol.iterator, {value: function* () {
                for (let i = 0; i < proxy.length; i++) yield proxy[i];
            }});
        }
        if (className === "mindustry.game.Teams") {
            Object.defineProperty(target, "eachEnemyCore", {value(team, callback) {
                for (const data of proxy.active) {
                    if (data.team !== team) data.cores.each(callback);
                }
            }});
        }
        if (className === "mindustry.game.Teams.TeamData") {
            Object.defineProperty(target, "toString", {value: () =>
                "TeamData{cores=" + proxy.cores + ", team=" + proxy.team + "}"});
        }
        if (key.startsWith("block-plan:")) {
            Object.setPrototypeOf(target, BlockPlan.prototype);
            Object.defineProperties(target, {
                config: {value: decodeLogicData(global.__hostGet(native, "config"))},
                toString: {value: () => "BlockPlan{x=" + proxy.x + ", y=" + proxy.y +
                    ", rotation=" + proxy.rotation + ", block=" + proxy.block + ", config=" + proxy.config + "}"}
            });
        }
        if (className === "arc.struct.Queue" && key.startsWith("teams:")) {
            const indexOf = value => {
                const predicate = typeof value === "function" || objectClasses.get(value) === "arc.func.Boolf";
                for (let i = 0; i < proxy.size; i++) {
                    const item = proxy.get(i);
                    if (predicate ? consume(value, item) : item === value) return i;
                }
                return -1;
            };
            const iterator = () => {
                let i = 0;
                return {
                    hasNext: () => i < proxy.size,
                    next: () => proxy.get(i++),
                    remove: () => { proxy.removeIndex(--i); },
                    reset: () => { i = 0; }
                };
            };
            Object.defineProperties(target, {
                [Symbol.iterator]: {value: function* () {
                    for (let i = 0; i < proxy.size; i++) yield proxy.get(i);
                }},
                iterator: {value: iterator},
                each: {value: callback => { for (const value of proxy) consume(callback, value); }},
                find: {value: callback => {
                    for (const value of proxy) if (consume(callback, value)) return value;
                    return null;
                }},
                contains: {value: value => indexOf(value) !== -1},
                indexOf: {value: indexOf},
                remove: {value: value => {
                    const index = indexOf(value);
                    if (index === -1) return false;
                    proxy.removeIndex(index);
                    return true;
                }},
                toArray: {value: () => global.__hostCall(native, "toArray")},
                toString: {value: () => "[" + Array.from(proxy, String).join(", ") + "]"}
            });
        }
        if (className === "arc.graphics.Pixmap" && key !== "atlas:Pixmap") {
            Object.setPrototypeOf(target, Pixmap.prototype);
            let pixels;
            Object.defineProperties(target, {
                toString: {value: () => "Pixmap:" + proxy.width + "x" + proxy.height},
                pixels: {get: () => pixels ??= new PixmapBuffer(proxy, 0, proxy.width * proxy.height * 4)},
                getPixels: {value: () => {
                    if (proxy.isDisposed()) throw new Error("Pixmap already disposed");
                    return proxy.pixels;
                }}
            });
        }
        if (key.startsWith("group:")) bindGroup(target, proxy, native, key);
        if (key.startsWith("unit:") || key.startsWith("building:") || key.startsWith("player:")
                || key.startsWith("bullet:") || key.startsWith("entity:")) {
            bindPosition(target, native);
        }
        if (key.startsWith("building:") || key.startsWith("unit:")) {
            Object.defineProperty(target, "isAdded", {value: () => global.__hostCall(native, "isAdded")});
        }
        if (key.startsWith("player:") || key.startsWith("building:") || key.startsWith("bullet:")) {
            bindTimer(target, native);
        }
        if (key.startsWith("entity:") || key.startsWith("player:") || key.startsWith("bullet:")
                || key.startsWith("updater:")) {
            Object.defineProperty(target, "toString", {value: () =>
                className.slice(className.lastIndexOf(".") + 1) + "#" + proxy.id});
        }
        if (key.startsWith("unit:") || key.startsWith("building:")) {
            Object.defineProperty(target, "toString", {value: () => global.__hostCall(native, "toString")});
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
            let contentMap;
            Object.defineProperties(target, {
                getById: {value: (type, id) => proxy.getByID(type, id)},
                getContentMap: {value: () => contentMap ??= global.__hostCall(native, "getContentMap")},
                each: {value(consumer) {
                    for (const values of proxy.getContentMap()) values.each(consumer);
                }},
                transformName: {value: name => activeMod === null
                    ? global.__hostCall(native, "transformName", name) : modName + "-" + name}
            });
            for (const [single, plural, kind] of contentAccessors) {
                Object.defineProperty(target, plural, {value: () => proxy.getBy(global.ContentType[kind])});
                Object.defineProperty(target, single, {value: arg => typeof arg === "number"
                    ? proxy.getByID(global.ContentType[kind], arg) : proxy.getByName(global.ContentType[kind], arg)});
            }
        }
        if (key === "content-constants:item") {
            for (const field of ["serpuloItems", "erekirItems", "erekirOnlyItems"]) {
                let items;
                Object.defineProperty(target, field, {get: () => items ??= new Seq(global.__hostGet(native, field))});
            }
        }
        if (key === "singleton:ContentType" || key === "singleton:KickReason") {
            Object.defineProperty(target, "all", {value: global.__hostGet(native, "all")});
        }
        if (key.startsWith("content-type:")) {
            Object.defineProperty(target, "contentClass", {get() {
                const name = global.__hostGet(native, "contentClass");
                if (name === null) return null;
                if (!descriptors.has(name)) descriptors.set(name, Object.freeze({name, adaptable: false}));
                return descriptors.get(name);
            }});
        }
        if (key.startsWith("content:")) {
            Object.defineProperty(target, "contentType", {
                get: () => global.__hostGet(native, "contentType")
            });
            if (nativeClass === "mindustry.ai.UnitCommand" || nativeClass === "mindustry.ai.UnitStance") {
                Object.defineProperty(target, "getIcon", {value() {
                    const icon = global.__hostCall(native, "getIcon");
                    return typeof icon === "string" ? global.Icon.icons.get(icon, global.Icon.cancel)
                        : new TextureRegionDrawable(icon.uiIcon);
                }});
            }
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
        if (arguments.length === 1) {
            if (typeof record.value === "function") return record.value();
            return record.value[record.method]();
        }
        if (typeof record.value === "function") return record.value(payload);
        return record.value[record.method](payload);
    };
    global.__dispatchPostedRunnable = function (id) {
        try { global.__dispatchHostEvent(id); }
        finally { global.__releaseHostCallback(id); }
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
        ["World", "mindustry.core.World"],
        ["Musics", "mindustry.gen.Musics"], ["Sounds", "mindustry.gen.Sounds"],
        ["SoundControl", "mindustry.audio.SoundControl"],
        ["Draw", "arc.graphics.g2d.Draw"], ["Fill", "arc.graphics.g2d.Fill"],
        ["Lines", "arc.graphics.g2d.Lines"], ["Time", "arc.util.Time"],
        ["Layer", "mindustry.graphics.Layer"],
        ["UiHotReload", "mindustry.ui.builder.UiHotReload"],
        ["Team", "mindustry.game.Team"], ["Groups", "mindustry.gen.Groups"],
        ["EntityGroup", "mindustry.entities.EntityGroup"],
        ["Gamemode", "mindustry.game.Gamemode"],
        ["LAccess", "mindustry.logic.LAccess"], ["GlobalVars", "mindustry.logic.GlobalVars"],
        ["Senseable", "mindustry.logic.Senseable"],
        ["ContentType", "mindustry.ctype.ContentType"], ["Items", "mindustry.content.Items"],
        ["DataAssetType", "mindustry.mod.data.DataAssetType"],
        ["Fx", "mindustry.content.Fx"],
        ["Blocks", "mindustry.content.Blocks"], ["Liquids", "mindustry.content.Liquids"],
        ["UnitTypes", "mindustry.content.UnitTypes"], ["Bullets", "mindustry.content.Bullets"],
        ["Weathers", "mindustry.content.Weathers"], ["Planets", "mindustry.content.Planets"],
        ["SectorPresets", "mindustry.content.SectorPresets"],
        ["UnitCommand", "mindustry.ai.UnitCommand"], ["UnitStance", "mindustry.ai.UnitStance"],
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
    const CacheLayer = global.CacheLayer = installClass("mindustry.graphics.CacheLayer", function (...args) {
        return global.__hostCall(global.__hostRoot("CacheLayer"), "new", ...args);
    }, false);
    installClass("mindustry.graphics.CacheLayer.ShaderLayer", function (...args) {
        return global.__hostCall(global.__hostRoot("CacheLayer"), "newShaderLayer", ...args);
    }, false);
    Object.setPrototypeOf(CacheLayer.ShaderLayer.prototype, CacheLayer.prototype);
    let cacheLayerArray;
    Object.defineProperty(CacheLayer, "all", {
        enumerable: true, get: () => cacheLayerArray ??= global.__hostRoot("CacheLayer").all
    });
    for (const key of ["water", "mud", "tar", "slag", "arkycite", "cryofluid", "space", "normal", "walls"]) {
        Object.defineProperty(CacheLayer, key, {enumerable: true, get: () => global.__hostRoot("CacheLayer")[key]});
    }
    for (const method of ["add", "addLast"]) {
        CacheLayer[method] = (...args) => {
            global.__hostCall(global.__hostRoot("CacheLayer"), method, ...args);
            cacheLayerArray = undefined;
        };
    }
    const Shader = global.Shader = installClass("arc.graphics.gl.Shader", function (...args) {
        return global.__hostCall(global.__hostRoot("Shaders"), "newShader", ...args);
    }, false);
    const Shaders = global.Shaders = installClass("mindustry.graphics.Shaders", function () {}, false);
    installClass("mindustry.graphics.Shaders.SurfaceShader", function (...args) {
        return global.__hostCall(global.__hostRoot("Shaders"), "newSurfaceShader", ...args);
    }, false);
    installClass("mindustry.graphics.Shaders.SpaceShader", function (...args) {
        return global.__hostCall(global.__hostRoot("Shaders"), "newSpaceShader", ...args);
    }, false);
    installClass("mindustry.graphics.Shaders.LoadShader", function (...args) {
        return global.__hostCall(global.__hostRoot("Shaders"), "newLoadShader", ...args);
    }, false);
    Object.setPrototypeOf(Shaders.SurfaceShader.prototype, Shader.prototype);
    Object.setPrototypeOf(Shaders.SpaceShader.prototype, Shaders.SurfaceShader.prototype);
    Object.setPrototypeOf(Shaders.LoadShader.prototype, Shader.prototype);
    for (const key of ["water", "mud", "tar", "slag", "arkycite", "cryofluid", "space", "caustics", "screenspace"]) {
        Object.defineProperty(Shaders, key, {enumerable: true, get: () => global.__hostRoot("Shaders")[key]});
    }
    global.Cubemap = installClass("arc.graphics.Cubemap", function (base) {
        return global.__hostRoot("Cubemap").new(base);
    }, false);
    // Source: core/src/mindustry/entities/Effect.java
    // Source: Arc/arc-core/src/arc/math/Scaled.java
    const Effect = global.Effect = installClass("mindustry.entities.Effect", function (life, clip, renderer) {
        if (arguments.length === 2) {
            renderer = clip;
            clip = 50;
        }
        if (typeof renderer !== "function" && typeof renderer?.get !== "function") {
            throw new TypeError("Effect requires a renderer");
        }
        return global.__hostRoot("Effect").new(life, clip,
            typeof renderer === "function" ? renderer : e => renderer.get(e));
    }, false);
    for (const key of ["all", ...staticEffectMethods]) {
        Object.defineProperty(Effect, key, {get: () => global.__hostRoot("Effect")[key]});
    }
    Object.defineProperty(Effect, Symbol.hasInstance, {value: value => classOf(value) === Effect.__hostClass});
    const f32 = Math.fround;
    const EffectContainer = installClass("mindustry.entities.Effect.EffectContainer", class {
        constructor() { this.set(0, null, 0, 0, 0, 0, 0, null); }
        set(id, color, time, lifetime, rotation, x, y, data) {
            this.id = id | 0;
            this.color = color;
            this.time = f32(time);
            this.lifetime = f32(lifetime);
            this.rotation = f32(rotation);
            this.x = f32(x);
            this.y = f32(y);
            this.data = data;
        }
        inner() { return this.innerContainer ??= new EffectContainer(); }
        scaled(lifetime, consumer) {
            const inner = this.inner();
            if (this.time <= f32(lifetime)) {
                inner.set(this.id, this.color, this.time, lifetime, this.rotation, this.x, this.y, this.data);
                consume(consumer, inner);
            }
        }
        fin(interp) {
            const t = f32(this.time / this.lifetime);
            return interp === undefined ? t : typeof interp === "function" ? interp(t) : interp.apply(t);
        }
        fout(param) {
            const t = this.fin();
            if (typeof param === "number") {
                const margin = f32(param), start = f32(1 - margin);
                return t >= start ? f32(1 - f32(f32(t - start) / margin)) : 1;
            }
            const out = f32(1 - t);
            return param === undefined ? out : typeof param === "function" ? param(out) : param.apply(out);
        }
        finpow() { return f32(1 + f32(Math.pow(f32(this.fin() - 1), 3))); }
        foutpow() { return f32(1 - this.finpow()); }
        finpowdown() { return f32(Math.pow(this.fin(), 3)); }
        foutpowdown() { return f32(1 - this.finpowdown()); }
        fslope() { return f32(f32(0.5 - Math.abs(f32(this.fin() - 0.5))) * 2); }
    }, false);
    const effectContainer = new EffectContainer();
    global.__dispatchEffect = function (callback, ...fields) {
        effectContainer.set(...fields);
        global.__dispatchHostEvent(callback, effectContainer);
        return f32(effectContainer.lifetime);
    };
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
    for (const kind of ["PatchAsset", "ContentAsset"]) {
        installClass("mindustry.mod.data." + kind, function (...args) {
            return global.__hostCall(global.__hostRoot("DataAssetType"), kind, ...args);
        }, false);
    }
    global.AudioSource = installClass("arc.audio.AudioSource", function () {
        throw new TypeError("AudioSource is abstract");
    }, false);
    for (const name of ["Sound", "Music", "RandomSound", "AudioBus"]) {
        global[name] = installClass("arc.audio." + name, function (...args) {
            return global.__hostCall(global.Core.audio, "__new" + name, ...args);
        }, false);
    }
    for (const type of [global.Sound, global.Music, global.AudioBus])
        Object.setPrototypeOf(type.prototype, global.AudioSource.prototype);
    Object.setPrototypeOf(global.RandomSound.prototype, global.Sound.prototype);
    global.Sound.createLazy = file => global.__hostCall(global.Core.audio, "__createLazy", file);
    global.Sound.createStream = file => global.__hostCall(global.Core.audio, "__createStream", file);
    global.Music.create = file => global.__hostCall(global.Core.audio, "__createMusic", file);
    for (const name of ["SoundLoop", "MusicContainer"]) {
        global[name] = installClass("mindustry.audio." + name, function (...args) {
            return global.__hostCall(global.Core.audio, "__new" + name, ...args);
        }, false);
    }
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
