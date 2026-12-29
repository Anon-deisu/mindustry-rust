// Source: core/src/mindustry/core/ContentLoader.java
package mindustry.core;

import arc.func.Cons;
import arc.struct.ObjectMap;
import arc.struct.Seq;
import mindustry.ai.*;
import mindustry.ctype.*;
import mindustry.entities.bullet.BulletType;
import mindustry.type.*;
import mindustry.world.Block;

/** Reference views of the Rust registry; native code binds the actual
 * ordinals, global-name winners and save-version block aliases. */
@SuppressWarnings("unchecked")
public class ContentLoader {
    private final Seq<Content>[] contents = new Seq[ContentType.all.length];
    private final ObjectMap<String, MappableContent>[] names = new ObjectMap[ContentType.all.length];
    private final ObjectMap<String, MappableContent> global = new ObjectMap<>();
    private final ObjectMap<String, String> aliases = new ObjectMap<>();
    private Content lastAdded;
    private String prefix;
    private MappableContent[][] temporaryMapper;

    public ContentLoader() {
        for (int i = 0; i < contents.length; i++) {
            contents[i] = new Seq<>();
            names[i] = new ObjectMap<>();
        }
    }
    private void reset(int kind) {
        names[kind].each((name, old) -> {
            if (global.get(name) == old) global.remove(name);
        });
        contents[kind].clear();
        names[kind].clear();
    }
    private void reset() {
        for (int kind = 0; kind < contents.length; kind++) reset(kind);
        lastAdded = null;
        temporaryMapper = null;
        aliases.clear();
    }
    private void append(int kind, Content content) { contents[kind].add(content); }
    private void index(int kind, MappableContent value, boolean winner) {
        names[kind].put(value.name, value);
        if (winner) global.put(value.name, value);
    }
    private void alias(String oldName, String name) { aliases.put(oldName, name); }
    private void loadContent(mindustry.mod.Mod mod, String prefix) {
        this.prefix = prefix;
        try {
            mod.loadContent();
        } finally {
            this.prefix = null;
        }
    }
    private void declare(int kind, String name, MappableContent value) {
        if (names[kind].containsKey(name))
            throw new IllegalArgumentException("Two content objects defined with the same name: '" + name + "'");
        append(kind, value);
        names[kind].put(name, value);
        global.put(name, value);
        lastAdded = value;
    }

    public Content getLastAdded() { return lastAdded; }
    public void setTemporaryMapper(MappableContent[][] mapper) { temporaryMapper = mapper; }
    public String transformName(String name) { return prefix == null ? name : prefix + name; }
    public MappableContent byName(String name) { return global.get(name); }
    public Seq<Content>[] getContentMap() { return contents; }
    public void each(Cons<Content> action) {
        for (Seq<Content> seq : contents) seq.each(action);
    }
    public <T extends MappableContent> T getByName(ContentType type, String name) {
        if (name == null) return null;
        if (type == ContentType.block) name = aliases.get(name, name);
        return (T)names[type.ordinal()].get(name);
    }
    public <T extends Content> T getByID(ContentType type, int id) {
        Seq<Content> values = contents[type.ordinal()];
        if (id < 0) return null;
        if (temporaryMapper != null) {
            MappableContent[] mapped = temporaryMapper[type.ordinal()];
            if (mapped != null && mapped.length != 0)
                return (T)(id >= mapped.length || mapped[id] == null ? values.get(0) : mapped[id]);
        }
        return id >= values.size ? null : (T)values.get(id);
    }
    public <T extends Content> Seq<T> getBy(ContentType type) {
        return (Seq<T>)contents[type.ordinal()];
    }
    public <T extends Content> ObjectMap<String, T> getNamesBy(ContentType type) {
        return (ObjectMap<String, T>)(ObjectMap<?, ?>)names[type.ordinal()];
    }

    public Seq<Block> blocks() { return getBy(ContentType.block); }
    public Block block(int id) { return getByID(ContentType.block, id); }
    public Block block(String name) { return getByName(ContentType.block, name); }
    public Seq<Item> items() { return getBy(ContentType.item); }
    public Item item(int id) { return getByID(ContentType.item, id); }
    public Item item(String name) { return getByName(ContentType.item, name); }
    public Seq<Liquid> liquids() { return getBy(ContentType.liquid); }
    public Liquid liquid(int id) { return getByID(ContentType.liquid, id); }
    public Liquid liquid(String name) { return getByName(ContentType.liquid, name); }
    public Seq<BulletType> bullets() { return getBy(ContentType.bullet); }
    public BulletType bullet(int id) { return getByID(ContentType.bullet, id); }
    public Seq<StatusEffect> statusEffects() { return getBy(ContentType.status); }
    public StatusEffect statusEffect(String name) { return getByName(ContentType.status, name); }
    public Seq<SectorPreset> sectors() { return getBy(ContentType.sector); }
    public SectorPreset sector(String name) { return getByName(ContentType.sector, name); }
    public Seq<UnitType> units() { return getBy(ContentType.unit); }
    public UnitType unit(int id) { return getByID(ContentType.unit, id); }
    public UnitType unit(String name) { return getByName(ContentType.unit, name); }
    public Seq<Planet> planets() { return getBy(ContentType.planet); }
    public Planet planet(String name) { return getByName(ContentType.planet, name); }
    public Seq<Weather> weathers() { return getBy(ContentType.weather); }
    public Weather weather(String name) { return getByName(ContentType.weather, name); }
    public Seq<UnitStance> unitStances() { return getBy(ContentType.unitStance); }
    public UnitStance unitStance(int id) { return getByID(ContentType.unitStance, id); }
    public UnitStance unitStance(String name) { return getByName(ContentType.unitStance, name); }
    public Seq<UnitCommand> unitCommands() { return getBy(ContentType.unitCommand); }
    public UnitCommand unitCommand(int id) { return getByID(ContentType.unitCommand, id); }
    public UnitCommand unitCommand(String name) { return getByName(ContentType.unitCommand, name); }
}
