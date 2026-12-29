// Source: core/src/mindustry/type/ItemStack.java
package mindustry.type;

import arc.struct.Seq;
import mindustry.content.Items;

public class ItemStack implements Comparable<ItemStack> {
    public static final ItemStack[] empty = {};
    public Item item;
    public int amount;

    public ItemStack() { this(Items.copper, 0); }
    public ItemStack(Item item, int amount) {
        this.item = item == null ? Items.copper : item;
        this.amount = amount;
    }
    public ItemStack set(Item item, int amount) {
        this.item = item;
        this.amount = amount;
        return this;
    }
    public ItemStack copy() { return new ItemStack(item, amount); }
    public static ItemStack[] with(Object... pairs) {
        ItemStack[] out = new ItemStack[pairs.length / 2];
        for (int i = 0; i < pairs.length; i += 2) {
            out[i / 2] = new ItemStack((Item)pairs[i], ((Number)pairs[i + 1]).intValue());
        }
        return out;
    }
    public static Seq<ItemStack> list(Object... pairs) { return new Seq<>(with(pairs)); }
    public static ItemStack[] mult(ItemStack[] stacks, float amount) {
        ItemStack[] out = new ItemStack[stacks.length];
        for (int i = 0; i < stacks.length; i++) {
            out[i] = new ItemStack(stacks[i].item, Math.round(stacks[i].amount * amount));
        }
        return out;
    }
    public static ItemStack[] copy(ItemStack[] stacks) {
        ItemStack[] out = new ItemStack[stacks.length];
        for (int i = 0; i < stacks.length; i++) out[i] = stacks[i].copy();
        return out;
    }
    @Override public int compareTo(ItemStack other) { return item.compareTo(other.item); }
    public boolean equals(ItemStack other) { return other != null && item == other.item && amount == other.amount; }
    @Override public boolean equals(Object other) { return other instanceof ItemStack && equals((ItemStack)other); }
    @Override public String toString() { return item + ": " + amount; }
}
