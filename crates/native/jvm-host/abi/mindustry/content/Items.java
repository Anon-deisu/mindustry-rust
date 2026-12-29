// Source: core/src/mindustry/content/Items.java
package mindustry.content;

import arc.struct.Seq;
import mindustry.type.Item;

/** References populated from the active Rust item table, before Mod.loadContent. */
public class Items {
    public static Item scrap, copper, lead, graphite, coal, titanium, thorium, silicon, plastanium,
        phaseFabric, surgeAlloy, sporePod, sand, blastCompound, pyratite, metaglass,
        beryllium, tungsten, oxide, carbide, fissileMatter, dormantCyst;
    public static Seq<Item> serpuloItems, erekirItems, erekirOnlyItems;
}
