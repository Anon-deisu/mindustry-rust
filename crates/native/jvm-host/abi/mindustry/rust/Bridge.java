package mindustry.rust;

import arc.files.Fi;
import java.io.File;
import java.io.IOException;
import mindustry.gen.Player;
import mindustry.mod.Mod;
import mindustry.mod.ModClassLoader;

/** The only JNI boundary. Game state, event order and command execution live in Rust. */
public final class Bridge {
    private final ModClassLoader loader = new ModClassLoader(Mod.class.getClassLoader());

    public Mod load(String source, String className, String config) throws Exception {
        ModClassLoader.Jar jar = loader.open(new File(source), new File(config));
        try {
            Class<?> main = Class.forName(className, true, jar);
            Class<?> parent = main.getSuperclass();
            if ((parent.getName().equals("mindustry.mod.Plugin") || parent.getName().equals("mindustry.mod.Mod"))
                    && parent.getClassLoader() != Mod.class.getClassLoader()) {
                throw new IllegalArgumentException("Mod JAR bundles its own Mindustry API; declare Mindustry as compileOnly.");
            }
            return main.asSubclass(Mod.class).getDeclaredConstructor().newInstance();
        } catch (Throwable failure) {
            loader.close(jar);
            throw failure;
        }
    }

    public void unload(Mod mod) throws IOException {
        loader.close((ModClassLoader.Jar)mod.getClass().getClassLoader());
    }

    public static Fi configFolder(Class<?> mod) {
        return new Fi(((ModClassLoader.Jar)mod.getClassLoader()).configuration);
    }

    public static native void register(boolean client, String text, String params, String description, Object callback);
    public static native void remove(boolean client, String text);
    public static native void prefix(boolean client, String prefix);
    public static native void sendMessage(Player player, String text);
    public static native void log(String level, String format, String[] arguments);
    public static native void subscribe(Class<?> type, Object listener);
    public static native boolean unsubscribe(Class<?> type, Object listener);
    public static native void declareContent(Object content);
}
