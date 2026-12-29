// Source: core/src/mindustry/ctype/ContentType.java
package mindustry.ctype;

import mindustry.type.*;
import mindustry.ai.*;
import mindustry.entities.bullet.BulletType;
import mindustry.world.Block;

/** The ordinals are also the Rust registry indices. */
public enum ContentType {
    item("items", Item.class), block("blocks", Block.class), mech_UNUSED,
    bullet("bullets", BulletType.class), liquid("liquids", Liquid.class),
    status("statuses", StatusEffect.class), unit("units", UnitType.class),
    weather("weather", Weather.class), effect_UNUSED, sector("sectors", SectorPreset.class),
    loadout_UNUSED, typeid_UNUSED, error, planet("planets", Planet.class),
    ammo_UNUSED, team("teams", TeamEntry.class), unitCommand("unitCommands", UnitCommand.class),
    unitStance("unitStances", UnitStance.class);

    public static final ContentType[] all = values();
    public final String folderName;
    public final Class<? extends Content> contentClass;

    ContentType() { this("unused", null); }
    ContentType(String folderName, Class<? extends Content> contentClass) {
        this.folderName = folderName;
        this.contentClass = contentClass;
    }
}
