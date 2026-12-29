// Source: core/src/mindustry/maps/Map.java
package mindustry.maps;

/** Read-only metadata of the native map in GameState. */
public class Map {
    public boolean custom = true, workshop;
    public int width, height, version = -1, build = -1, spawns;
    private String name = "unknown", author = "unknown", description = "unknown";
    private String plainName = "unknown", plainAuthor = "unknown", plainDescription = "unknown";

    public String name() { return name; }
    public String author() { return author; }
    public String description() { return description; }
    public String plainName() { return plainName; }
    public String plainAuthor() { return plainAuthor; }
    public String plainDescription() { return plainDescription; }
}
