// Source: core/src/mindustry/mod/Mods.java
package mindustry.mod;

import arc.files.Fi;
import mindustry.rust.Bridge;

/** Class-loader and configuration access for loaded mods. */
public class Mods {
    private final ClassLoader loader;
    public Mods(ClassLoader loader) { this.loader = loader; }
    public ClassLoader mainLoader() { return loader; }
    public Fi getConfigFolder(Mod mod) {
        Fi directory = Bridge.configFolder(mod.getClass());
        directory.mkdirs();
        return directory;
    }
    public Fi getConfig(Mod mod) { return getConfigFolder(mod).child("config.json"); }
}
