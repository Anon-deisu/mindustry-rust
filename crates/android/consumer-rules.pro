# Mod classes link to the Arc/Mindustry ABI by name. JNI also looks up
# AndroidLauncher, mindustry.rust.Bridge and their methods by name.
-keep class arc.** { *; }
-keep class mindustry.** { *; }
-keep class rhino.** { *; }
-keep class com.android.dex.** { *; }
-keep class com.android.dx.** { *; }
