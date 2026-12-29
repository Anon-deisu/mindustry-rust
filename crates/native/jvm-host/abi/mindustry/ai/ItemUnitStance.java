// Source: core/src/mindustry/ai/ItemUnitStance.java
package mindustry.ai;
import mindustry.type.Item;

public class ItemUnitStance extends UnitStance {
    public final Item item;
    private ItemUnitStance(String name, short id) {
        super(name, id);
        item = null;
    }
}
