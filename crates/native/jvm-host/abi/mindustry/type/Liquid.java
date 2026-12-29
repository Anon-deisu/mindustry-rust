// Source: core/src/mindustry/type/Liquid.java
package mindustry.type;

import arc.graphics.Color;
import mindustry.ctype.*;

public class Liquid extends UnlockableContent {
    public static final int animationFrames = 50;
    public static float animationScaleGas = 190f, animationScaleLiquid = 230f;
    public boolean gas, blockReactive = true, coolant = true, moveThroughBlocks;
    public boolean incinerable = true, capPuddles = true, hidden;
    public Color color, gasColor = Color.lightGray.cpy(), barColor, lightColor = Color.clear.cpy();
    public float flammability, temperature = 0.5f, heatCapacity = 0.5f, viscosity = 0.5f;
    public float explosiveness, particleSpacing = 60f, boilPoint = 2f;
    public StatusEffect effect = mindustry.content.StatusEffects.none;

    public Liquid(String name, Color color) {
        super(name);
        this.color = color.cpy();
    }
    public Liquid(String name) { this(name, Color.black); }
    private Liquid(String name, short id) { super(name, id); }
    @Override public ContentType getContentType() { return ContentType.liquid; }
    @Override public String toString() { return localizedName; }
    public boolean isHidden() { return hidden; }
    public boolean canExtinguish() { return flammability < 0.1f && temperature <= 0.5f; }
    public Color barColor() { return barColor == null ? color : barColor; }
}
