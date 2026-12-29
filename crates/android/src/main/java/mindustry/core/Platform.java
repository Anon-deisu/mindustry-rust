// Source: core/src/mindustry/core/Platform.java, android/src/mindustry/android/AndroidLauncher.java
package mindustry.core;

import arc.files.Fi;
import mindustry.android.AndroidRhinoContext;

@FunctionalInterface
public interface Platform {
    ClassLoader loadJar(Fi jar, ClassLoader parent) throws Exception;

    default rhino.Context getScriptContext() {
        return AndroidRhinoContext.enter();
    }
}
