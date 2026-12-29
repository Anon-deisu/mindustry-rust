// Source: core/src/mindustry/mod/Mod.java
package mindustry.mod;

import arc.files.Fi;
import arc.util.CommandHandler;
import mindustry.graphics.MultiPacker;
import mindustry.Vars;

/** Binary method descriptors and the original optional overrides. */
public abstract class Mod {
    public Fi getConfigFolder() { return Vars.mods.getConfigFolder(this); }
    public Fi getConfig() { return Vars.mods.getConfig(this); }
    public void init() {}
    public void loadContent() {}
    public void packSprites(MultiPacker packer) {}
    public void registerServerCommands(CommandHandler handler) {}
    public void registerClientCommands(CommandHandler handler) {}
}
