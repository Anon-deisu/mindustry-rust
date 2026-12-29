// Source: android/src/mindustry/android/AndroidRhinoContext.java
package mindustry.android;

import java.io.File;
import java.io.IOException;
import rhino.Context;
import rhino.ContextFactory;
import rhino.GeneratedClassLoader;

/** ART types needed by Java mods. The factory binding and DEX lifecycle run in Rust. */
public final class AndroidRhinoContext {
    private static File cacheDirectory, codeCacheDirectory;

    static void bind(android.content.Context app) {
        cacheDirectory = app.getCacheDir();
        codeCacheDirectory = app.getCodeCacheDir();
    }

    public static Context enter() {
        return enter(cacheDirectory);
    }

    public static native Context enter(File cacheDirectory);

    public static class AndroidContextFactory extends ContextFactory {
        private final File cache;

        public AndroidContextFactory(File cache) {
            this.cache = cache;
            initApplicationClassLoader(createClassLoader(AndroidContextFactory.class.getClassLoader()));
        }

        @Override public BaseAndroidClassLoader createClassLoader(ClassLoader parent) {
            return new BaseAndroidClassLoader(parent, cache);
        }

        @Override protected void onContextReleased(Context cx) {
            super.onContextReleased(cx);
            ((BaseAndroidClassLoader)cx.getApplicationClassLoader()).reset();
        }
    }

    // The loader owns all state as ordinary Java objects. No native allocations
    // survive a call, so Rhino can release loaders through normal ART collection.
    static final class BaseAndroidClassLoader extends ClassLoader implements GeneratedClassLoader {
        private String dexPath, codeCache;
        private byte[] last;

        BaseAndroidClassLoader(ClassLoader parent, File cache) {
            super(parent);
            initialize(cache, codeCacheDirectory);
        }

        private native void initialize(File cache, File codeCache);
        private native Class<?> define(String name, byte[] data) throws IOException, ClassNotFoundException;
        synchronized native void reset();

        @Override public synchronized Class<?> defineClass(String name, byte[] data) {
            try {
                return define(name, data);
            } catch (IOException | ClassNotFoundException failure) {
                throw new RuntimeException("Failed to define class", failure);
            }
        }

        @Override public synchronized native Class<?> loadClass(String name, boolean resolve)
            throws ClassNotFoundException;

        // DexClassLoader and InMemoryDexClassLoader perform linking on ART.
        @Override public void linkClass(Class<?> generated) {}
    }
}
