package mindustry.rust;

import arc.files.Fi;
import arc.util.CommandHandler;
import java.io.File;
import java.io.IOException;
import java.lang.ref.WeakReference;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Map;
import java.util.WeakHashMap;
import mindustry.Vars;
import mindustry.core.NetServer;
import mindustry.gen.Player;
import mindustry.mod.Mod;
import mindustry.mod.ModClassLoader;
import mindustry.mod.Mods;
import mindustry.net.NetConnection;
import mindustry.server.ServerControl;

/** The only JNI boundary. Game state, event order and command execution live in Rust. */
public final class Bridge {
    /** Supplied by the Android Activity to create a DexClassLoader on ART. */
    public interface JarFactory {
        ClassLoader loadJar(String source, ClassLoader parent) throws IOException;
    }

    private static final Map<Class<?>, File> configs = Collections.synchronizedMap(new WeakHashMap<>());
    private final ModClassLoader loader = new ModClassLoader(Mod.class.getClassLoader());
    private final Map<Mod, ClassLoader> jars = new IdentityHashMap<>();
    public Bridge(boolean headless, String directory, JarFactory factory) {
        if (factory == null) {
            Vars.platform = (jar, parent) -> ModClassLoader.open(jar.file(), parent);
        } else {
            // The client owns its Activity; the static mod API must not retain it.
            WeakReference<JarFactory> activity = new WeakReference<>(factory);
            Vars.platform = (jar, parent) -> activity.get().loadJar(jar.file().getPath(), parent);
        }
        Vars.headless = headless;
        Vars.mobile = Vars.android = factory != null;
        Vars.ios = false;
        Vars.modDirectory = new Fi(directory);
        Vars.dataDirectory = Vars.modDirectory.parent();
        Vars.screenshotDirectory = Vars.dataDirectory.child("screenshots");
        Vars.customMapDirectory = Vars.dataDirectory.child("maps");
        Vars.mapPreviewDirectory = Vars.dataDirectory.child("previews");
        Vars.saveDirectory = Vars.dataDirectory.child("saves");
        Vars.tmpDirectory = Vars.dataDirectory.child("tmp");
        Vars.assetCacheDirectory = Vars.dataDirectory.child("assetCache");
        Vars.schematicDirectory = Vars.dataDirectory.child("schematics");
        Vars.bebuildDirectory = Vars.dataDirectory.child("be_builds");
        Vars.serverCacheFile = Vars.dataDirectory.child("server_list.json");
        Vars.mods = new Mods(loader);
        Vars.content = new mindustry.core.ContentLoader();
        Vars.state = new mindustry.core.GameState();
        Vars.world = new mindustry.core.World();
        Vars.player = null;
        Vars.netServer = null;
        Vars.netClient = null;
        ServerControl.instance = null;
    }

    public Mod load(String source, String className, String config) throws Exception {
        ClassLoader jar = Vars.platform.loadJar(new Fi(source), loader);
        loader.addChild(jar);
        Class<?> main = null;
        try {
            main = Class.forName(className, true, jar);
            Class<?> parent = main.getSuperclass();
            if ((parent.getName().equals("mindustry.mod.Plugin") || parent.getName().equals("mindustry.mod.Mod"))
                    && parent.getClassLoader() != Mod.class.getClassLoader()) {
                throw new IllegalArgumentException("Mod JAR bundles its own Mindustry API; declare Mindustry as compileOnly.");
            }
            configs.put(main, new File(config));
            Mod mod = main.asSubclass(Mod.class).getDeclaredConstructor().newInstance();
            jars.put(mod, jar);
            return mod;
        } catch (Throwable failure) {
            if (main != null) configs.remove(main);
            loader.close(jar);
            throw failure;
        }
    }

    public void unload(Mod mod) throws IOException {
        configs.remove(mod.getClass());
        loader.close(jars.remove(mod));
    }

    public void seed(CommandHandler handler, String[] metadata, boolean client) {
        handler.seed(metadata);
        if (client && Vars.netServer == null) {
            Vars.netServer = new NetServer(handler);
            if (!Vars.headless) Vars.netClient = new mindustry.core.NetClient();
        }
    }

    public void init(Mod mod, CommandHandler handler) {
        if (Vars.headless && ServerControl.instance == null) {
            ServerControl.instance = new ServerControl(handler);
        }
        mod.init();
    }

    public static Fi configFolder(Class<?> mod) {
        File folder = configs.get(mod);
        if (folder == null) throw new IllegalArgumentException("Mod is not loaded yet (or missing)!");
        return new Fi(folder);
    }

    public static native void register(boolean client, String text, String params, String description, Object callback);
    public static native void remove(boolean client, String text);
    public static native void prefix(boolean client, String prefix);
    public static native void sendMessage(String text);
    public static native void packetChanged(boolean server, boolean binary, String type, arc.struct.Seq<?> handlers);
    public static native void packet(NetConnection target, boolean server, boolean reliable, String type, String text, byte[] bytes);
    public static native void chat(Object target, Player from, String text, String raw, boolean format);
    public static native void announce(NetConnection target, String text);
    public static native void infoMessage(NetConnection target, String text);
    public static native void infoToast(NetConnection target, String text, float duration);
    public static native void warningToast(NetConnection target, int unicode, String text);
    public static native void infoPopup(NetConnection target, boolean reliable, boolean withId,
        String text, String id, float duration, int align, int top, int left, int bottom, int right);
    public static native void hudText(NetConnection target, String text, boolean reliable);
    public static native void hideHudText(NetConnection target);
    public static native void log(String level, String format, String[] arguments);
    public static native void subscribe(Object type, String name, Object listener);
    public static native boolean unsubscribe(Class<?> type, Object listener);
    public static native void fire(Object type, Object event);
    public static native void clearEvents();
    public static native void declareContent(Object content);
    public static native mindustry.world.Tile tile(int x, int y);
    public static native boolean worldQuery(int kind, int x, int y);
}
