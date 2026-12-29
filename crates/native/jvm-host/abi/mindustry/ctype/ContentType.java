// Source: core/src/mindustry/ctype/ContentType.java
package mindustry.ctype;

import mindustry.type.*;
import mindustry.world.Block;

/** The ordinals are also the Rust registry indices. */
public enum ContentType {
    item("items", Item.class), block("blocks", Block.class), mech_UNUSED,
    bullet("bullets", null), liquid("liquids", Liquid.class),
    status("statuses", StatusEffect.class), unit("units", UnitType.class),
    weather("weather", null), effect_UNUSED, sector("sectors", null),
    loadout_UNUSED, typeid_UNUSED, error, planet("planets", null),
    ammo_UNUSED, team("teams", null), unitCommand("unitCommands", null),
    unitStance("unitStances", null);

    public static final ContentType[] all = values();
    public final String folderName;
    public final Class<? extends Content> contentClass;

    ContentType() { this("unused", null); }
    ContentType(String folderName, Class<? extends Content> contentClass) {
        this.folderName = folderName;
        this.contentClass = contentClass;
    }
}
