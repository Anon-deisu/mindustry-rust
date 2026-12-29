// Source: core/src/mindustry/mod/Mod.java
package mindustry.mod;

import arc.files.Fi;
import arc.util.CommandHandler;
import mindustry.graphics.MultiPacker;
import mindustry.rust.Bridge;

/** Binary method descriptors and the original optional overrides. */
public abstract class Mod {
    public Fi getConfigFolder() {
        Fi directory = Bridge.configFolder(getClass());
        directory.mkdirs();
        return directory;
    }
    public Fi getConfig() { return getConfigFolder().child("config.json"); }
    public void init() {}
    public void loadContent() {}
    public void packSprites(MultiPacker packer) {}
    public void registerServerCommands(CommandHandler handler) {}
    public void registerClientCommands(CommandHandler handler) {}
}
