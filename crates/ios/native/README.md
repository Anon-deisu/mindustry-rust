# UIKit host integration

native/main.m calls mi_ios_run_application (MIAppDelegate.m). AppDelegate owns
the ES3 EAGLContext, drawable and display link. Its C callbacks enter the Rust
native_runtime owner, which creates exactly one ClientRuntime::with_startup.
build.rs compiles MIAppDelegate.m and MIPlatformDocuments.m with ARC/blocks for
iOS and links UIKit, Foundation, QuartzCore and OpenGLES. It does nothing native
on other targets. Cargo produces rlib + staticlib; native/main.m is the app entry,
not an additional Rust main or a second UIApplication.

## Apple host assembly (integrate/release owner only)

1. Integrate the ios_next, platform_next, lifecycle_next and mobile_host_next
   packages and their recorded dependencies in one snapshot.
2. On macOS with the matching Xcode iOS SDK, compile the Rust static library for
   the chosen device/simulator architecture. Set IPHONEOS_DEPLOYMENT_TARGET=15.0
   (the pinned iOS manifest minimum). Use the same SDK/deployment target for C/ObjC.
3. In the iOS application target compile only native/main.m; link the Rust
   libmindustry_ios.a, its native dependencies and the Apple frameworks reported
   by the Rust staticlib build, including the four frameworks above. The other
   two .m files are already compiled by build.rs; do not compile them a second time.
4. Use reference/Mindustry/ios/Info.plist.xml with the release owner's app.name,
   app.executable, app.id, app.version and app.build substitutions. Preserve its
   fullscreen, all-orientation and document-type declarations. Include the
   reference iOS LaunchScreen storyboard and app icon asset catalog.
5. Copy the actual processed game assets into the application resource folder
   named assets. The native host checks that directory; it does not substitute
   a working-directory or desktop asset path. Configure signing for the real app.

No generated Xcode project, signing identity, asset rebuild or native install is
part of this source package. Windows source/patch inspection does not establish
Apple SDK compilation, linking, simulator/device launch, store acceptance, native
audio compatibility or the renderer's ES3 compatibility.

## Username backend contract

ClientServices::username calls mi_ios_documents_username, which calls Foundation
NSUserName() (NSPathUtilities, imported by Foundation/UIKit), returning its UTF-8
current process account name. This is not UIDevice.name, a player name, an Apple ID
or a synthesized string. A missing native value is an error. There is no env,
getpwuid/passwd, empty-string or other alternative. The exact equality between
Foundation's result and RoboVM System.getProperty("user.name") is unproven in the
pinned Mindustry/Arc trees; this native backend contract does not claim it.
lifecycle_next reads the service once for initial loading; retained Application
attachments use the stored os_username and the same injected service object.

## Main-thread lifetime

MINativeRuntime outlives Rust Owner and all EAGL resources. Owner destruction
disposes/drops the canonical runtime before AppDelegate deletes the drawable and
context. Documents/Services share the original Rc-backed queue and native delegate,
not copied settings or world state. Pause/resume retains those objects and the
same surface. Drawable resize replaces only native GL buffers. No application or
service is constructed during resume/resize. If a future native context-loss
notification uses ClientRuntime detach/attach, that same runtime/service must be
retained; no context-loss callback is currently synthesized for EAGL.

UIKit touch, text, preedit and resize callbacks append to a separate owner inbox;
they do not borrow a runtime currently rendering or changing IME focus. The frame
takes one queue snapshot. Input before first scene load has no receiver. All
coordinates remain physical pixels; native contentScaleFactor is supplied once.
Scale addition (+0.5 iPad, -0.5 phone) is passed through ClientStartup, not multiplied
into physical density. platform_next evaluates the pinned Scl formula.

OpenURL copies the file while UIKit's NSURL and security scope are alive, then
queues its persistent Documents path. Browser copies occur inside NSFileCoordinator
ForUploading accessors, followed by scope release, one browser dismissal and
posted canonical consumer delivery. Rust no longer recopies the returned copy.
Export names select a staging file; only PendingFileDialog.complete(true), after
the canonical writer, presents the share sheet. Cancel/errors never share.

The removed uncalled get_script_context/enter_interpreted_script_context policy
hooks were authorized by the parent after consumer search. Canonical Application
still lazily creates Scripts::new for script-bearing mods; Boa interprets its
bytecode. Rhino optimization level -1 has no matching Boa API and no fake
optimization state or success-returning script stub is provided.
