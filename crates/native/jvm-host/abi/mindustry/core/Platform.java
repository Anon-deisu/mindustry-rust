// Source: core/src/mindustry/core/Platform.java
package mindustry.core;

import arc.files.Fi;

/** Desktop/server ABI. The Android source set adds its ART-backed script context. */
@FunctionalInterface
public interface Platform {
    ClassLoader loadJar(Fi jar, ClassLoader parent) throws Exception;
}
