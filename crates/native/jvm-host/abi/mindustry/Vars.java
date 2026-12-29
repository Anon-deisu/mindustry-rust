// Source: core/src/mindustry/Vars.java
package mindustry;

import arc.files.Fi;
import mindustry.core.NetServer;
import mindustry.mod.Mods;

/** Native application context visible to mod bytecode. */
public class Vars {
    public static boolean headless, mobile, android, ios;
    public static Fi dataDirectory, screenshotDirectory, customMapDirectory, mapPreviewDirectory,
        saveDirectory, tmpDirectory, modDirectory, assetCacheDirectory, schematicDirectory,
        bebuildDirectory, serverCacheFile;
    public static Mods mods;
    public static mindustry.core.Platform platform;
    public static mindustry.core.ContentLoader content;
    public static mindustry.core.GameState state;
    public static mindustry.core.World world;
    public static mindustry.gen.Player player;
    public static NetServer netServer;
    public static mindustry.core.NetClient netClient;
}
