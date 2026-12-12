package mindustry.rust;

import android.app.Activity;
import android.os.Build;
import com.android.dex.Dex;
import com.android.dx.cf.direct.DirectClassFile;
import com.android.dx.cf.direct.StdAttributeFactory;
import com.android.dx.command.dexer.DxContext;
import com.android.dx.dex.DexOptions;
import com.android.dx.dex.cf.CfOptions;
import com.android.dx.dex.cf.CfTranslator;
import com.android.dx.dex.file.DexFile;
import com.android.dx.merge.CollisionPolicy;
import com.android.dx.merge.DexMerger;
import dalvik.system.DexClassLoader;
import dalvik.system.InMemoryDexClassLoader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;

/** SDK/dx operations for the Rust-owned generated-class context. */
public final class AndroidDex extends ClassLoader {
    public AndroidDex(ClassLoader parent) { super(parent); }

    public byte[] translate(String name, byte[] bytes) throws IOException {
        DexOptions options = new DexOptions();
        DexFile dex = new DexFile(options);
        DirectClassFile file = new DirectClassFile(bytes, name.replace('.', '/') + ".class", true);
        file.setAttributeFactory(StdAttributeFactory.THE_ONE);
        file.getMagic();
        dex.add(CfTranslator.translate(new DxContext(), file, null, new CfOptions(), options, dex));
        return dex.toDex(null, false);
    }
    public byte[] merge(byte[] fresh, byte[] previous) throws IOException {
        return new DexMerger(new Dex[]{new Dex(fresh), new Dex(previous)},
            CollisionPolicy.KEEP_FIRST, new DxContext()).merge().getBytes();
    }
    public Class<?> memory(String name, byte[] dex) throws ClassNotFoundException {
        return new InMemoryDexClassLoader(ByteBuffer.wrap(dex), getParent()).loadClass(name);
    }
    public Class<?> file(String name, String dex, String cache) throws ClassNotFoundException {
        return new DexClassLoader(dex, cache, null, getParent()).loadClass(name);
    }
    public Class<?> loaded(String name) { return findLoadedClass(name); }
    public Class<?> parent(String name) throws ClassNotFoundException { return getParent().loadClass(name); }

    // AndroidLauncher.loadJar: read-only jar, own classes first, then parent.
    public static ClassLoader jar(Activity activity, String path, ClassLoader parent) throws IOException {
        File jar = new File(path);
        try {
            jar.setReadOnly();
            return new DexClassLoader(path, activity.getFilesDir().getPath(), null, parent) {
                @Override protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
                    Class<?> loaded = findLoadedClass(name);
                    if (loaded == null) {
                        try { loaded = findClass(name); }
                        catch (ClassNotFoundException | NoClassDefFoundError missing) { return parent.loadClass(name); }
                    }
                    if (resolve) resolveClass(loaded);
                    return loaded;
                }
            };
        } catch (SecurityException error) {
            if (Build.VERSION.SDK_INT < 27) throw error;
            String name = jar.getName();
            int dot = name.lastIndexOf('.');
            File directory = new File(new File(activity.getCacheDir(), "mods"), dot == -1 ? name : name.substring(0, dot));
            if (directory.equals(jar.getParentFile())) throw error;
            File cached = new File(directory, Long.toHexString(jar.lastModified()) + ".zip");
            if (!cached.exists() || jar.length() != cached.length()) {
                if (!directory.isDirectory() && !directory.mkdirs()) throw new IOException("Cannot create " + directory);
                try (FileInputStream input = new FileInputStream(jar); FileOutputStream output = new FileOutputStream(cached)) {
                    byte[] buffer = new byte[65536];
                    int count;
                    while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
                }
            }
            cached.setReadOnly();
            return jar(activity, cached.getPath(), parent);
        }
    }
}
