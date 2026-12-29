// Source: core/src/mindustry/world/Tile.java
package mindustry.world;

import mindustry.game.Team;
import mindustry.gen.Building;

/** Original grid identity, not a wrapper for a packed position. */
public class Tile {
    public short x, y;
    public byte data, floorData, overlayData;
    public int extraData;
    public Building build;
    private Block block;
    private short floorId, overlayId;
    private int index;
    private float worldX, worldY, drawX, drawY;
    public int pos() { return (x << 16) | (y & 65535); }
    public int array() { return index; }
    public float worldx() { return worldX; }
    public float worldy() { return worldY; }
    public float drawx() { return drawX; }
    public float drawy() { return drawY; }
    public float getX() { return drawX; }
    public float getY() { return drawY; }
    public Block block() { return block; }
    public short blockID() { return block.id; }
    public short floorID() { return floorId; }
    public short overlayID() { return overlayId; }
    public Team team() { return build == null ? Team.derelict : build.team; }
}
