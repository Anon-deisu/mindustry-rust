// Source: core/src/mindustry/world/meta/BlockGroup.java
package mindustry.world.meta;

public enum BlockGroup {
    none, walls(true), projectors(true), turrets(true), transportation(true), power,
    liquids(true), drills, units, logic(true), payloads(true), heat(true);

    public final boolean anyReplace;
    BlockGroup() { this(false); }
    BlockGroup(boolean anyReplace) { this.anyReplace = anyReplace; }
}
