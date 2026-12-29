// Source: core/src/mindustry/ctype/MappableContent.java
package mindustry.ctype;

import mindustry.rust.Bridge;

public abstract class MappableContent extends Content {
    public final String name;
    private String registeredName;

    public MappableContent(String name) {
        registeredName = name;
        Bridge.declareContent(this);
        this.name = registeredName;
    }

    /** Existing Rust content is already registered and owns its ordinal. */
    protected MappableContent(String name, short id) {
        this.name = name;
        this.id = id;
    }

    @Override public String toString() { return name; }
}
