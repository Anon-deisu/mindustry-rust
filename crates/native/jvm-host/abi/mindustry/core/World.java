// Source: core/src/mindustry/core/World.java
package mindustry.core;

import mindustry.gen.Building;
import mindustry.rust.Bridge;
import mindustry.world.Tile;

/** Tile receivers are resolved from the active native world, never a cloned grid. */
public class World {
    public int tileChanges = 1, floorChanges = 1;
    private int width, height;
    private boolean generating, invalidMap;

    public boolean isGenerating() { return generating; }
    public boolean isInvalidMap() { return invalidMap; }
    public int width() { return width; }
    public int height() { return height; }
    public int unitWidth() { return width * 8; }
    public int unitHeight() { return height * 8; }
    public Tile tile(int x, int y) {
        return x < 0 || x >= width || y < 0 || y >= height ? null : Bridge.tile(x, y);
    }
    public Tile tile(int pos) { return tile((short)(pos >>> 16), (short)pos); }
    public Tile tileBuilding(int x, int y) {
        Tile tile = tile(x, y);
        return tile == null || tile.build == null ? tile : tile.build.tile;
    }
    public Building build(int x, int y) {
        Tile tile = tile(x, y);
        return tile == null ? null : tile.build;
    }
    public Building build(int pos) { return build((short)(pos >>> 16), (short)pos); }
    public Tile tileWorld(float x, float y) { return tile(toTile(x), toTile(y)); }
    public Building buildWorld(float x, float y) { return build(toTile(x), toTile(y)); }
    public static float conv(float coord) { return coord / 8f; }
    public static float unconv(float coord) { return coord * 8f; }
    public static int toTile(float coord) { return Math.round(conv(coord)); }
    public int packArray(int x, int y) { return x + y * width; }
    public boolean solid(int x, int y) { return Bridge.worldQuery(0, x, y); }
    public boolean passable(int x, int y) { return Bridge.worldQuery(1, x, y); }
    public boolean wallSolid(int x, int y) { return Bridge.worldQuery(2, x, y); }
    public boolean wallSolidFull(int x, int y) { return Bridge.worldQuery(3, x, y); }
    public boolean isAccessible(int x, int y) { return Bridge.worldQuery(4, x, y); }
}
