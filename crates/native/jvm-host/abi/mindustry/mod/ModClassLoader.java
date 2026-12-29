// Source: core/src/mindustry/mod/ModClassLoader.java
// Source: core/src/mindustry/core/Platform.java
// Source: core/src/mindustry/mod/ClassLoaderCloser.java
package mindustry.mod;

import java.io.File;
import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.concurrent.CopyOnWriteArrayList;

/** The common parent consults loaded dependency JARs in registration order.
 * A child always looks inside its own JAR before delegating to the API. */
public final class ModClassLoader extends ClassLoader {
    static { registerAsParallelCapable(); }
    private final CopyOnWriteArrayList<ClassLoader> children = new CopyOnWriteArrayList<>();
    private final ThreadLocal<Boolean> childLookup = ThreadLocal.withInitial(() -> false);

    public ModClassLoader(ClassLoader api) { super(api); }
    public void addChild(ClassLoader loader) { children.add(loader); }

    @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
        if (childLookup.get()) {
            childLookup.set(false);
            throw new ClassNotFoundException(name);
        }
        ClassNotFoundException last = null;
        for (ClassLoader child : children) {
            try {
                childLookup.set(true);
                return child.loadClass(name);
            } catch (ClassNotFoundException missing) {
                last = missing;
            } finally {
                childLookup.remove();
            }
        }
        throw last == null ? new ClassNotFoundException(name) : last;
    }

    public Jar open(File file, File configuration) throws IOException {
        Jar jar = new Jar(file.toURI().toURL(), this, configuration);
        addChild(jar);
        return jar;
    }

    public void close(Jar jar) throws IOException {
        children.remove(jar);
        jar.close();
    }

    public static final class Jar extends URLClassLoader {
        static { registerAsParallelCapable(); }
        public final File configuration;

        private Jar(URL file, ClassLoader parent, File configuration) {
            super(new URL[]{file}, parent);
            this.configuration = configuration;
        }

        @Override protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            Class<?> found;
            synchronized (getClassLoadingLock(name)) {
                found = findLoadedClass(name);
                if (found == null) {
                    try {
                        found = findClass(name);
                    } catch (ClassNotFoundException missing) {
                        found = null;
                    }
                }
            }
            if (found == null) return getParent().loadClass(name);
            if (resolve) resolveClass(found);
            return found;
        }
    }
}
