// Source: core/src/mindustry/type/Category.java
package mindustry.type;

public enum Category {
    turret, production, distribution, liquid, power, defense, crafting, units, effect, logic;
    public static final Category[] all = values();
    public Category next() { return all[(ordinal() + 1) % all.length]; }
    public Category prev() { return all[(ordinal() + all.length - 1) % all.length]; }
}
