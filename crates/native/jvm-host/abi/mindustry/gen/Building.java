// Source: core/src/mindustry/entities/comp/BuildingComp.java
package mindustry.gen;

import mindustry.game.Team;
import mindustry.world.Block;
import mindustry.world.Tile;

/** Bound to the building allocation, even when a tile gets a new building. */
public class Building {
    public int id, rotation;
    public Tile tile;
    public Block block;
    public Team team;
    public float x, y, health, maxHealth, efficiency;
    public boolean dead, enabled;
    private boolean added;
    private int position;
    public int id() { return id; }
    public int pos() { return position; }
    public int tileX() { return (short)(position >>> 16); }
    public int tileY() { return (short)position; }
    public Team team() { return team; }
    public float x() { return x; }
    public float y() { return y; }
    public float getX() { return x; }
    public float getY() { return y; }
    public float health() { return health; }
    public float maxHealth() { return maxHealth; }
    public float healthf() { return health / maxHealth; }
    public boolean dead() { return dead; }
    public boolean isAdded() { return added; }
}
