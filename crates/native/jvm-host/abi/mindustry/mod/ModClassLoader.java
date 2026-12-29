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
    static {
        // Android's older ART class loaders do not expose this API.
        if (!"Dalvik".equals(System.getProperty("java.vm.name"))) registerAsParallelCapable();
    }
    private final CopyOnWriteArrayList<ClassLoader> children = new CopyOnWriteArrayList<>();
    private final ThreadLocal<Boolean> childLookup = new ThreadLocal<Boolean>() {
        @Override protected Boolean initialValue() { return Boolean.FALSE; }
    };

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

    public static ClassLoader open(File file, ClassLoader parent) throws IOException {
        return new Jar(file.toURI().toURL(), parent);
    }

    public void close(ClassLoader jar) throws IOException {
        children.remove(jar);
        if (jar instanceof URLClassLoader) ((URLClassLoader)jar).close();
    }

    public static final class Jar extends URLClassLoader {
        static { registerAsParallelCapable(); }
        private Jar(URL file, ClassLoader parent) {
            super(new URL[]{file}, parent);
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
