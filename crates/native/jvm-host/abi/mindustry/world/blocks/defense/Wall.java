// Source: core/src/mindustry/world/blocks/defense/Wall.java
package mindustry.world.blocks.defense;

import arc.graphics.Color;
import mindustry.world.Block;
import mindustry.world.meta.BlockGroup;

public class Wall extends Block {
    public float lightningChance = -1f, lightningDamage = 20f, chanceDeflect = -1f;
    public int lightningLength = 17;
    public Color lightningColor = Color.valueOf("f3e979"), flashColor = Color.white;
    public boolean flashHit, autotile;

    private Wall(String name, short id) { super(name, id); }
    public Wall(String name) {
        super(name, "mindustry.world.blocks.defense.Wall");
        solid = destructible = true;
        group = BlockGroup.walls;
        buildCostMultiplier = 6f;
        canOverdrive = drawDisabled = false;
        crushDamageMultiplier = 5f;
        priority = -3f;
        envEnabled = -1;
    }
}
