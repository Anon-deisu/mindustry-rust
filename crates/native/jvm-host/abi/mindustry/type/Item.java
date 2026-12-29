// Source: core/src/mindustry/type/Item.java
package mindustry.type;

import arc.graphics.Color;
import mindustry.ctype.*;

public class Item extends UnlockableContent {
    public Color color;
    public float explosiveness, flammability, radioactivity, charge, cost = 1f, healthScaling;
    public int hardness, frames, transitionFrames;
    public float frameTime = 5f;
    public boolean lowPriority, buildable = true, hidden;

    public Item(String name, Color color) {
        super(name);
        this.color = color;
    }
    public Item(String name) { this(name, Color.black.cpy()); }
    private Item(String name, short id) {
        super(name, id);
        color = new Color();
    }
    @Override public ContentType getContentType() { return ContentType.item; }
    @Override public String toString() { return localizedName; }
    public boolean isHidden() { return hidden; }
}
