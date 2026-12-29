# iOS

Open `xcode/Mindustry.xcodeproj` on macOS with Xcode and the Rust toolchain
installed. The target supports iOS 15+ and a single UIKit window scene.
GLKView requests OpenGL ES 3 first and then ES 2, as in Arc's IOSGraphics.
Select the app's signing team and bundle identifier for a
device build.

Install Rust targets for the selected destinations:

```sh
rustup target add aarch64-apple-ios       # devices
rustup target add aarch64-apple-ios-sim   # Apple Silicon simulator
rustup target add x86_64-apple-ios        # Intel simulator
```

The **Build Rust client** phase runs Cargo for the selected architectures
and puts `libmindustry_ios.a` in the configuration's built-products
directory. Xcode links that archive into the application; no external game
library or generated launcher is required. Keep the local upstream icons
and launch storyboard in `reference/Mindustry/ios/data`. Stage game resources
in `target/assets`, or set the `MINDUSTRY_ASSETS` build setting.

`xcode/main.m` calls `mindustry_ios_main`. The scene creates the shared
`mindustry_client` on the main thread after binding the GLKView drawable.
Each draw passes its actual framebuffer, dimensions and safe area. The
client owns the simulation, settings and input driver. UIKit manages
document access, text dialogs and the activity sheet; deferred exports
are shared only after a successful write.
