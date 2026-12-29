// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
package mindustry.world.blocks.distribution;

import mindustry.world.Block;
import mindustry.world.meta.BlockGroup;

public class Conveyor extends Block {
    public float speed, displayedSpeed;
    public boolean pushUnits = true;
    public Block junctionReplacement, bridgeReplacement;

    private Conveyor(String name, short id) { super(name, id); }
    public Conveyor(String name) {
        super(name, "mindustry.world.blocks.distribution.Conveyor");
        rotate = update = hasItems = true;
        group = BlockGroup.transportation;
        itemCapacity = 3;
        priority = -1f;
        conveyorPlacement = underBullets = true;
        ambientSoundVolume = 0.0022f;
        unloadable = false;
    }
}
