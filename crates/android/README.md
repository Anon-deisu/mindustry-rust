# Android host

`mindustry-android` is the Activity/JNI adapter. The embedding game supplies
the client, renderer, assets and Android build. To integrate it:

1. Include `src/main/java`, merge `src/main/AndroidManifest.xml` (compile SDK
   33 or newer) and include `consumer-rules.pro` when shrinking the app.
2. In the application's Rust `cdylib`, implement `AndroidApplication`,
   `AndroidClient` and `MobileClient` for the game client. Invoke
   `mindustry_android::android_main!(GameClient);` at crate scope to export
   `JNI_OnLoad`. Package the resulting `libmindustry_android.so` for each ABI.
3. `AndroidApplication::create` receives the Activity and a local `JNIEnv`
   on the GL thread at the first surface resize. Retain Java objects across
   calls only as global references. `initialize_client` and `restore_gl`
   report whether the actual context supports GLES3; GLES2 remains supported.
4. Return `AndroidRequest::ClientLoaded` once `with_mobile_context` can lend
   the live simulation, handler and camera. `scene_touch` owns a pointer by
   handling its Down. Queue button clicks in `take_actions`; the driver drains
   them on the same input frame. `render_client` receives the same
   `MobileInput` for drawing and returns platform requests. Do not run a
   second input update or clear `InputState` in the renderer.

The UI thread queues MotionEvents, intents, picker results and lifecycle
changes to the GL thread. The driver uses stable Arc slots, bottom-left
backbuffer pixels and the same `System.nanoTime()` clock for touches and
frames. Pause, focus loss and stream cancellation release active contacts
without turning them into taps.
