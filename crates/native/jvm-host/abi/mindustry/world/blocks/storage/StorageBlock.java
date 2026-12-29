// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
package mindustry.world.blocks.storage;

import mindustry.world.Block;
import mindustry.world.meta.BlockGroup;

public class StorageBlock extends Block {
    public boolean coreMerge = true;
    private StorageBlock(String name, short id) { super(name, id); }
    public StorageBlock(String name) {
        super(name, "mindustry.world.blocks.storage.StorageBlock");
        hasItems = solid = sync = destructible = separateItemCapacity = true;
        group = BlockGroup.transportation;
        allowResupply = drawCached = true;
        envEnabled = -1;
        drawDynamic = false;
    }
}
