# iOS host

Open `xcode/Mindustry.xcodeproj` with an iOS 15+ deployment target. The app
uses `xcode/main.m`, `Info.plist`, the local iOS app icons and launch storyboard
in `reference/Mindustry/ios/data`, and the staged asset tree described in
`docs/ASSETS.md`. The build phase copies that tree to the app's `assets/`
directory and the launch image to `Logo.png`. Set `MINDUSTRY_ASSETS` if staging
outside `target/assets`.

The app links a Rust **game client** static library. Set
`MINDUSTRY_CLIENT_LIBRARY` to its path; the default is
`target/<Rust iOS target>/<profile>/libmindustry_app.a`. In that library,
export the entrypoint with `mindustry_ios::ios_main!(GameClient::new());`.
The Rust library must target the same device or simulator architecture as
Xcode. Select a bundle identifier and signing team for device installs.

The client implements `IosClient` and `MobileClient`. Its constructor runs
before UIKit. In `initialize`, the drawable's GLES context is current: move
the supplied settings dialog and bundle into the game's `Ui`, and use the
supplied bindings with the live input handler. Return
`IosRequest::ClientLoaded` once from `render` after the client finishes loading.
The launcher then configures that UI, dispatches pending imports, and runs
touch handling and per-frame updates against the client's borrowed world.
The client lends the same camera, player and simulation through
`with_mobile_context`; the renderer consumes the resulting camera and input.

The workspace supplies the native host and shared input, not an iOS
implementation of the desktop client or a prebuilt game archive. Host-side
Rust tests exercise the portable parts. UIKit, GLES, signing and device
operation require the Apple SDK and game archive.
