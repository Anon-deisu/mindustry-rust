# Android

This Gradle application packages `mindustry-android` as
`libmindustry_android.so`. The existing GLSurfaceView Activity drives the
shared `mindustry_client` on its GL thread. The application requires Android
API 21 or newer. It requests OpenGL ES 3 and uses ES 2 if EGL cannot create
an ES 3 context.

## Build

Use the checkout's local reference tree (including Android resources) and
the staged game resources in `target/assets`. Set `ANDROID_HOME` to a local
Android SDK with platform 36, build tools and NDK installed, set
`ANDROID_NDK_HOME` to the NDK directory, and use JDK 17. With Rust installed,
run from the workspace root:

```powershell
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
.\reference\Mindustry\gradlew.bat -p crates/android assembleDebug
```

On Unix use `sh reference/Mindustry/gradlew -p crates/android assembleDebug`.
The Gradle task invokes cargo-ndk for the requested ABIs. Pass
`-PmindustryAbis=arm64-v8a` for an ARM64-only build, or
`-PmindustryAssets=/absolute/staged/path` for a different asset directory.
APKs are written to `crates/android/build/outputs/apk/`. Release signing
uses the distributor's own certificate.

The APK includes the Java mod ABI in `crates/native/jvm-host/abi`. The
Activity binds the existing ART VM and its global application context;
the game is not a second Java process. On first launch after installation,
the client extracts APK assets to private, non-backed-up storage so the
shared file tree can open real paths. Game data uses the external app
directory. Document imports and exports are streamed through the system
content resolver; exports are copied only after the game finishes writing.

Compiled Java mods can use `Vars.platform.loadJar` and
`Vars.platform.getScriptContext()`. Gradle packages Anuken's Rhino and the
repackaged Android dx library for this Java API. The Rust JNI host translates
generated classes, merges DEX files and loads them through ART. API 26+ uses
an in-memory DEX; older versions use the application's cache directories.
The game's own script runtime remains Boa. The shared desktop/server Java ABI
does not require Rhino or an Android SDK.
